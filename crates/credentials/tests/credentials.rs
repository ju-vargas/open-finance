//! Invariantes e regras do contexto Credentials (C1-C4).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;
use std::sync::Mutex;

use credentials::{
    Credential, CredentialError, CredentialEvent, CredentialId, CredentialProvider,
    CredentialRepository, CredentialSecret, Keychain, KeychainError, RepositoryError,
    SecretReference, configure_credential, credential_configured_at, forget_orphan_secrets,
    get_secret, in_memory::InMemoryCredentialRepository, remove_credential,
};
use time::{OffsetDateTime, macros::datetime};
use zeroize::Zeroizing;

const NOW: OffsetDateTime = datetime!(2026-12-18 10:00 UTC);
const LATER: OffsetDateTime = datetime!(2026-12-19 10:00 UTC);

// ---------- cofre falso (C3) ----------

#[derive(Default)]
struct FakeKeychain {
    secrets: Mutex<BTreeMap<String, Vec<u8>>>,
    unavailable: Mutex<bool>,
    fail_delete: Mutex<bool>,
    fail_delete_of: Mutex<Option<String>>,
}

impl FakeKeychain {
    fn raw(&self, reference: &str) -> Option<Vec<u8>> {
        self.secrets.lock().unwrap().get(reference).cloned()
    }
    fn put(&self, reference: &str, secret: &[u8]) {
        self.secrets
            .lock()
            .unwrap()
            .insert(reference.to_owned(), secret.to_vec());
    }
    fn set_unavailable(&self, value: bool) {
        *self.unavailable.lock().unwrap() = value;
    }
    fn check(&self) -> Result<(), KeychainError> {
        if *self.unavailable.lock().unwrap() {
            Err(KeychainError::Unavailable)
        } else {
            Ok(())
        }
    }
}

impl Keychain for FakeKeychain {
    fn store(&self, reference: &SecretReference, secret: &[u8]) -> Result<(), KeychainError> {
        self.check()?;
        self.secrets
            .lock()
            .unwrap()
            .insert(reference.as_str().to_owned(), secret.to_vec());
        Ok(())
    }
    fn read(
        &self,
        reference: &SecretReference,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, KeychainError> {
        self.check()?;
        Ok(self
            .secrets
            .lock()
            .unwrap()
            .get(reference.as_str())
            .cloned()
            .map(Zeroizing::new))
    }
    fn delete(&self, reference: &SecretReference) -> Result<(), KeychainError> {
        self.check()?;
        if *self.fail_delete.lock().unwrap()
            || self.fail_delete_of.lock().unwrap().as_deref() == Some(reference.as_str())
        {
            return Err(KeychainError::Unavailable);
        }
        self.secrets.lock().unwrap().remove(reference.as_str());
        Ok(())
    }
}

/// Repositório que recusa gravar: para conferir a compensação no cofre (C4).
struct BrokenRepository;

impl CredentialRepository for BrokenRepository {
    fn by_provider(&self, _: CredentialProvider) -> Result<Option<Credential>, RepositoryError> {
        Ok(None)
    }
    fn add(&self, _: &mut Credential) -> Result<(), RepositoryError> {
        Err(RepositoryError::Unavailable)
    }
    fn save(&self, _: &mut Credential) -> Result<(), RepositoryError> {
        Err(RepositoryError::Unavailable)
    }
    fn remove(&self, _: CredentialProvider) -> Result<(), RepositoryError> {
        Err(RepositoryError::Unavailable)
    }
}

fn pluggy(id: &str, secret: &str) -> CredentialSecret {
    CredentialSecret::open_finance(id, secret).unwrap()
}

fn new_id(id: &str) -> CredentialId {
    CredentialId::new(id).unwrap()
}

fn open_finance_ref() -> String {
    SecretReference::for_provider(CredentialProvider::OpenFinance)
        .as_str()
        .to_owned()
}

// ---------- segredos ----------

#[test]
fn segredo_invalido_e_recusado() {
    for (id, secret) in [
        ("", "s"),
        ("id", ""),
        ("com espaco", "s"),
        ("id", "tab\tdentro"),
        ("id", "fim\u{1b}[0m"),
    ] {
        assert_eq!(
            CredentialSecret::open_finance(id, secret).err(),
            Some(CredentialError::InvalidSecret),
            "{id:?}"
        );
    }
    let long = "x".repeat(513);
    assert_eq!(
        CredentialSecret::open_finance("id", &long).err(),
        Some(CredentialError::InvalidSecret)
    );
    assert!(CredentialSecret::open_finance("id", &"x".repeat(512)).is_ok());
}

#[test]
fn segredo_vai_ao_cofre_e_volta_igual() {
    let secret = pluggy("client-123", "s3cr3t");
    let bytes = secret.to_bytes();
    let back = CredentialSecret::from_bytes(CredentialProvider::OpenFinance, &bytes).unwrap();
    assert_eq!(back.open_finance_parts(), ("client-123", "s3cr3t"));
}

#[test]
fn so_o_open_finance_e_provedor() {
    assert_eq!(CredentialProvider::ALL, [CredentialProvider::OpenFinance]);
    assert_eq!(CredentialProvider::OpenFinance.as_str(), "open-finance");
}

// ---------- ConfigureCredential ----------

#[test]
fn configurar_guarda_o_segredo_so_no_cofre_e_levanta_o_evento() {
    let repo = InMemoryCredentialRepository::default();
    let keychain = FakeKeychain::default();
    configure_credential(
        &repo,
        &keychain,
        new_id("c1"),
        pluggy("client-123", "SUPERSECRETO"),
        NOW,
    )
    .unwrap();

    let stored = keychain.raw(&open_finance_ref()).unwrap();
    assert!(String::from_utf8(stored).unwrap().contains("SUPERSECRETO"));

    let credential = repo
        .by_provider(CredentialProvider::OpenFinance)
        .unwrap()
        .unwrap();
    assert_eq!(credential.provider(), CredentialProvider::OpenFinance);
    assert_eq!(credential.configured_at(), NOW);
    assert_eq!(credential.secret_reference().as_str(), open_finance_ref());
    let snapshot = format!("{:?}", credential.snapshot());
    assert!(
        !snapshot.contains("SUPERSECRETO"),
        "o registro não leva o segredo"
    );

    let events = repo.outbox().unwrap();
    assert!(matches!(
        events.as_slice(),
        [CredentialEvent::CredentialConfigured {
            provider: CredentialProvider::OpenFinance,
            ..
        }]
    ));
    assert!(!format!("{events:?}").contains("SUPERSECRETO"));
}

#[test]
fn configurar_de_novo_substitui_a_credencial_do_provedor_c1() {
    let repo = InMemoryCredentialRepository::default();
    let keychain = FakeKeychain::default();
    configure_credential(
        &repo,
        &keychain,
        new_id("c1"),
        pluggy("velho", "antigo"),
        NOW,
    )
    .unwrap();
    configure_credential(
        &repo,
        &keychain,
        new_id("c2"),
        pluggy("novo", "atual"),
        LATER,
    )
    .unwrap();

    let secret = get_secret(&repo, &keychain, CredentialProvider::OpenFinance)
        .unwrap()
        .unwrap();
    assert_eq!(secret.open_finance_parts(), ("novo", "atual"));
    let credential = repo
        .by_provider(CredentialProvider::OpenFinance)
        .unwrap()
        .unwrap();
    assert_eq!(credential.configured_at(), LATER);
    assert_eq!(
        credential.id().as_str(),
        "c1",
        "continua a mesma credencial"
    );
    assert_eq!(repo.outbox().unwrap().len(), 2);
}

#[test]
fn falha_no_registro_devolve_o_cofre_como_estava_c4() {
    let keychain = FakeKeychain::default();
    // Sem segredo antes: o segredo novo é apagado.
    let err = configure_credential(
        &BrokenRepository,
        &keychain,
        new_id("c1"),
        pluggy("id", "s"),
        NOW,
    )
    .unwrap_err();
    assert_eq!(err, CredentialError::StorageUnavailable);
    assert_eq!(keychain.raw(&open_finance_ref()), None);

    // Com segredo antes: o anterior volta.
    let repo = InMemoryCredentialRepository::default();
    configure_credential(
        &repo,
        &keychain,
        new_id("c1"),
        pluggy("velho", "antigo"),
        NOW,
    )
    .unwrap();
    let before = keychain.raw(&open_finance_ref());
    configure_credential(
        &BrokenRepository,
        &keychain,
        new_id("c2"),
        pluggy("novo", "atual"),
        NOW,
    )
    .unwrap_err();
    assert_eq!(keychain.raw(&open_finance_ref()), before);
}

#[test]
fn sem_cofre_nada_e_registrado() {
    let repo = InMemoryCredentialRepository::default();
    let keychain = FakeKeychain::default();
    keychain.set_unavailable(true);
    let err =
        configure_credential(&repo, &keychain, new_id("c1"), pluggy("id", "s"), NOW).unwrap_err();
    assert_eq!(err, CredentialError::KeychainUnavailable);
    assert!(
        repo.by_provider(CredentialProvider::OpenFinance)
            .unwrap()
            .is_none()
    );
}

#[test]
fn uma_credencial_por_provedor_com_duas_chamadas_simultaneas_c1() {
    let repo = InMemoryCredentialRepository::default();
    let keychain = FakeKeychain::default();
    let results = std::thread::scope(|s| {
        let a =
            s.spawn(|| configure_credential(&repo, &keychain, new_id("a"), pluggy("a", "1"), NOW));
        let b =
            s.spawn(|| configure_credential(&repo, &keychain, new_id("b"), pluggy("b", "2"), NOW));
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert!(
        results.iter().all(Result::is_ok),
        "a segunda substitui a primeira"
    );
    assert!(
        repo.by_provider(CredentialProvider::OpenFinance)
            .unwrap()
            .is_some()
    );
    assert_eq!(repo.count().unwrap(), 1);
}

// ---------- RemoveCredential e GetSecret ----------

#[test]
fn remover_apaga_o_registro_e_o_segredo_c2() {
    let repo = InMemoryCredentialRepository::default();
    let keychain = FakeKeychain::default();
    configure_credential(&repo, &keychain, new_id("c1"), pluggy("id", "s"), NOW).unwrap();
    remove_credential(&repo, &keychain, CredentialProvider::OpenFinance).unwrap();
    assert!(
        repo.by_provider(CredentialProvider::OpenFinance)
            .unwrap()
            .is_none()
    );
    assert_eq!(keychain.raw(&open_finance_ref()), None);
    assert!(
        get_secret(&repo, &keychain, CredentialProvider::OpenFinance)
            .unwrap()
            .is_none()
    );
    // Remover o que não existe não é erro.
    remove_credential(&repo, &keychain, CredentialProvider::OpenFinance).unwrap();
}

#[test]
fn registro_sem_segredo_no_cofre_e_avisado() {
    let repo = InMemoryCredentialRepository::default();
    let keychain = FakeKeychain::default();
    configure_credential(&repo, &keychain, new_id("c1"), pluggy("id", "s"), NOW).unwrap();
    keychain
        .delete(&SecretReference::for_provider(
            CredentialProvider::OpenFinance,
        ))
        .unwrap();
    assert_eq!(
        get_secret(&repo, &keychain, CredentialProvider::OpenFinance).err(),
        Some(CredentialError::SecretMissing)
    );
}

#[test]
fn status_mostra_so_quando_foi_configurada() {
    let repo = InMemoryCredentialRepository::default();
    let keychain = FakeKeychain::default();
    assert_eq!(
        credential_configured_at(&repo, CredentialProvider::OpenFinance).unwrap(),
        None
    );
    configure_credential(&repo, &keychain, new_id("c1"), pluggy("id", "s"), NOW).unwrap();
    assert_eq!(
        credential_configured_at(&repo, CredentialProvider::OpenFinance).unwrap(),
        Some(NOW)
    );
}

#[test]
fn erros_nao_mostram_o_segredo() {
    let err = CredentialSecret::open_finance("id", "SEGREDO COM ESPACO")
        .err()
        .unwrap();
    assert!(!format!("{err:?} {err}").contains("SEGREDO"));
}

// ---------- snapshot ----------

#[test]
fn credencial_restaurada_e_igual() {
    let repo = InMemoryCredentialRepository::default();
    let keychain = FakeKeychain::default();
    configure_credential(&repo, &keychain, new_id("c1"), pluggy("id", "s"), NOW).unwrap();
    let credential = repo
        .by_provider(CredentialProvider::OpenFinance)
        .unwrap()
        .unwrap();
    let mut restored = Credential::restore(credential.snapshot()).unwrap();
    assert_eq!(restored.snapshot(), credential.snapshot());
    assert!(restored.take_events().is_empty());

    let mut bad = credential.snapshot();
    bad.secret_reference = SecretReference::new("credential/claude-api").unwrap();
    assert_eq!(
        Credential::restore(bad).err(),
        Some(CredentialError::InvalidSnapshot)
    );
}

#[test]
fn segredo_que_sobrou_no_cofre_e_apagado_depois_c5() {
    let repo = InMemoryCredentialRepository::default();
    let keychain = FakeKeychain::default();
    configure_credential(&repo, &keychain, new_id("c1"), pluggy("id", "s"), NOW).unwrap();

    *keychain.fail_delete.lock().unwrap() = true;
    assert_eq!(
        remove_credential(&repo, &keychain, CredentialProvider::OpenFinance).err(),
        Some(CredentialError::KeychainUnavailable)
    );
    assert!(
        repo.by_provider(CredentialProvider::OpenFinance)
            .unwrap()
            .is_none()
    );
    assert!(
        keychain.raw(&open_finance_ref()).is_some(),
        "o segredo sobrou"
    );

    *keychain.fail_delete.lock().unwrap() = false;
    forget_orphan_secrets(&repo, &keychain).unwrap();
    assert_eq!(keychain.raw(&open_finance_ref()), None);
}

const RETIRED_CLAUDE: &str = "credential/claude-api";

#[test]
fn o_segredo_com_registro_fica_e_a_chave_antiga_do_claude_sai_cr2() {
    let repo = InMemoryCredentialRepository::default();
    let keychain = FakeKeychain::default();
    configure_credential(&repo, &keychain, new_id("c1"), pluggy("id", "s"), NOW).unwrap();
    keychain.put(RETIRED_CLAUDE, b"sk-ant-x");
    forget_orphan_secrets(&repo, &keychain).unwrap();
    assert!(
        keychain.raw(&open_finance_ref()).is_some(),
        "o que tem registro fica"
    );
    assert_eq!(keychain.raw(RETIRED_CLAUDE), None);
}

#[test]
fn a_chave_antiga_do_claude_sai_mesmo_sem_registro_nenhum_cr2() {
    let repo = InMemoryCredentialRepository::default();
    let keychain = FakeKeychain::default();
    keychain.put(&open_finance_ref(), b"id\nsobrou");
    keychain.put(RETIRED_CLAUDE, b"sk-ant-x");
    forget_orphan_secrets(&repo, &keychain).unwrap();
    assert_eq!(keychain.raw(&open_finance_ref()), None);
    assert_eq!(keychain.raw(RETIRED_CLAUDE), None);
}

#[test]
fn sem_nada_no_cofre_a_limpeza_nao_falha_cr2() {
    let repo = InMemoryCredentialRepository::default();
    let keychain = FakeKeychain::default();
    forget_orphan_secrets(&repo, &keychain).unwrap();
}

#[test]
fn a_falha_ao_apagar_a_chave_antiga_nao_pula_a_outra_limpeza_cr2() {
    let repo = InMemoryCredentialRepository::default();
    let keychain = FakeKeychain::default();
    keychain.put(&open_finance_ref(), b"id\nsobrou");
    keychain.put(RETIRED_CLAUDE, b"sk-ant-x");
    *keychain.fail_delete_of.lock().unwrap() = Some(RETIRED_CLAUDE.to_owned());
    assert_eq!(
        forget_orphan_secrets(&repo, &keychain).err(),
        Some(CredentialError::KeychainUnavailable)
    );
    assert_eq!(keychain.raw(&open_finance_ref()), None);
    assert!(keychain.raw(RETIRED_CLAUDE).is_some());

    *keychain.fail_delete_of.lock().unwrap() = None;
    forget_orphan_secrets(&repo, &keychain).unwrap();
    assert_eq!(
        keychain.raw(RETIRED_CLAUDE),
        None,
        "a próxima abertura tenta de novo"
    );
}

#[test]
fn a_falha_ao_apagar_o_orfao_nao_pula_a_chave_antiga_cr2() {
    let repo = InMemoryCredentialRepository::default();
    let keychain = FakeKeychain::default();
    keychain.put(&open_finance_ref(), b"id\nsobrou");
    keychain.put(RETIRED_CLAUDE, b"sk-ant-x");
    *keychain.fail_delete_of.lock().unwrap() = Some(open_finance_ref());
    assert_eq!(
        forget_orphan_secrets(&repo, &keychain).err(),
        Some(CredentialError::KeychainUnavailable)
    );
    assert_eq!(keychain.raw(RETIRED_CLAUDE), None);
}
