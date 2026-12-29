//! A chave do banco no cofre do sistema e o código de recuperação (K1, K2).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use std::sync::Arc;

use adapters::{
    DATABASE_KEY, DATABASE_KEY_PENDING, DatabaseKey, Opened, RecoveryCode, StartupError,
    StoreError, open_app, recover_app,
};
use app::Clock;
use common::*;
use credentials::Keychain;
use time::{Date, OffsetDateTime};

struct FixedClock;

impl Clock for FixedClock {
    fn today(&self) -> Date {
        TODAY
    }
    fn now(&self) -> OffsetDateTime {
        NOW
    }
}

fn open_with(
    path: &std::path::Path,
    keychain: &Arc<FakeKeychain>,
) -> Result<Opened<FixedClock>, StartupError> {
    open_app(path, keychain.clone(), FixedClock)
}

fn code_of(opened: &Opened<FixedClock>) -> Option<String> {
    opened
        .database
        .recovery_code()
        .unwrap()
        .map(|c| c.as_str().to_owned())
}

/// Um dado qualquer gravado, para conferir que continua lá.
fn write_something(opened: &Opened<FixedClock>) {
    opened.app.configure_open_finance("id", "segredo").unwrap();
}

fn has_something(opened: &Opened<FixedClock>) -> bool {
    opened
        .app
        .credential_status(credentials::CredentialProvider::OpenFinance)
        .unwrap()
        .configured
}

// ---------- código de recuperação ----------

#[test]
fn codigo_tem_13_grupos_de_4_e_o_verificador() {
    let code = RecoveryCode::of(&key());
    let groups: Vec<&str> = code.as_str().split('-').collect();
    assert_eq!(groups.len(), 14);
    assert!(groups[..13].iter().all(|g| g.len() == 4));
    assert_eq!(groups[13].len(), 1);
    let back = RecoveryCode::parse(code.as_str()).unwrap();
    assert_eq!(RecoveryCode::of(&back).as_str(), code.as_str());
}

#[test]
fn codigo_aceita_minusculas_espacos_e_letras_parecidas() {
    for bytes in [[0u8; 32], [0xffu8; 32], [7u8; 32]] {
        let code = RecoveryCode::of(&DatabaseKey::from_bytes(bytes));
        let canonical = code.as_str().to_owned();
        let sloppy = canonical
            .to_lowercase()
            .replace('-', " ")
            .replace('1', "l")
            .replace('0', "o");
        let parsed = RecoveryCode::parse(&format!("  {sloppy}\n")).unwrap();
        assert_eq!(RecoveryCode::of(&parsed).as_str(), canonical);
    }
}

fn compact(code: &RecoveryCode) -> Vec<char> {
    code.as_str().chars().filter(|c| *c != '-').collect()
}

const SYMBOLS: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ*~$=U";

#[test]
fn qualquer_caractere_trocado_e_recusado() {
    let code = RecoveryCode::of(&key());
    let chars = compact(&code);
    assert_eq!(chars.len(), 53);
    for position in 0..chars.len() {
        for symbol in SYMBOLS.chars().filter(|s| *s != chars[position]) {
            let mut wrong = chars.clone();
            wrong[position] = symbol;
            let text: String = wrong.into_iter().collect();
            assert_eq!(
                RecoveryCode::parse(&text).err(),
                Some(StartupError::InvalidRecoveryCode),
                "posição {position}"
            );
        }
    }
}

#[test]
fn dois_vizinhos_invertidos_sao_recusados() {
    for bytes in [
        [7u8; 32],
        [0x5au8; 32],
        *b"0123456789abcdef0123456789abcdef",
    ] {
        let chars = compact(&RecoveryCode::of(&DatabaseKey::from_bytes(bytes)));
        for i in 0..chars.len() - 1 {
            if chars[i] == chars[i + 1] {
                continue;
            }
            let mut wrong = chars.clone();
            wrong.swap(i, i + 1);
            let text: String = wrong.into_iter().collect();
            assert_eq!(
                RecoveryCode::parse(&text).err(),
                Some(StartupError::InvalidRecoveryCode),
                "posições {i} e {}",
                i + 1
            );
        }
    }
}

#[test]
fn codigo_com_tamanho_ou_sobra_errada_e_recusado() {
    let chars = compact(&RecoveryCode::of(&key()));
    let text: String = chars.iter().collect();
    assert!(RecoveryCode::parse(&text[..52]).is_err());
    assert!(RecoveryCode::parse(&format!("{text}0")).is_err());
    assert!(RecoveryCode::parse("").is_err());
    assert!(RecoveryCode::parse(&text.replace('Z', "!")).is_err() || !text.contains('Z'));

    // 52 dígitos com os 4 bits de sobra diferentes de zero, com verificador certo.
    let mut digits = vec![0u32; 52];
    digits[51] = 1;
    let check = digits.iter().fold(0u32, |r, d| (r * 32 + d) % 37);
    let text: String = digits
        .iter()
        .chain(std::iter::once(&check))
        .map(|d| SYMBOLS.chars().nth(*d as usize).unwrap())
        .collect();
    assert_eq!(
        RecoveryCode::parse(&text).err(),
        Some(StartupError::InvalidRecoveryCode)
    );
}

// ---------- primeira abertura (K1) ----------

#[test]
fn primeira_abertura_gera_a_chave_guarda_no_cofre_e_mostra_o_codigo() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    let opened = open_with(&path, &keychain).unwrap();
    let stored = keychain.raw(DATABASE_KEY).unwrap();
    assert_eq!(stored.len(), 32);
    assert_ne!(stored, vec![0u8; 32]);
    let code = code_of(&opened).unwrap();
    let parsed = RecoveryCode::parse(&code).unwrap();
    assert_eq!(
        RecoveryCode::of(&parsed).as_str(),
        RecoveryCode::of(&DatabaseKey::from_bytes(stored.try_into().unwrap())).as_str()
    );
}

#[test]
fn chaves_de_bancos_diferentes_sao_diferentes() {
    let (_d1, p1) = temp_db();
    let (_d2, p2) = temp_db();
    let k1 = Arc::new(FakeKeychain::default());
    let k2 = Arc::new(FakeKeychain::default());
    drop(open_with(&p1, &k1).unwrap());
    drop(open_with(&p2, &k2).unwrap());
    assert_ne!(k1.raw(DATABASE_KEY), k2.raw(DATABASE_KEY));
}

#[test]
fn o_codigo_volta_a_cada_abertura_ate_ser_confirmado() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    let first = open_with(&path, &keychain).unwrap();
    let code = code_of(&first).unwrap();
    drop(first); // o app caiu antes de mostrar o código

    let second = open_with(&path, &keychain).unwrap();
    assert_eq!(code_of(&second).as_deref(), Some(code.as_str()));
    second.database.acknowledge_recovery_code().unwrap();
    assert_eq!(code_of(&second), None);
    drop(second);

    let third = open_with(&path, &keychain).unwrap();
    assert_eq!(code_of(&third), None);
}

#[test]
fn chave_no_cofre_sem_banco_cria_o_banco_com_ela_e_mostra_o_codigo() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    keychain.put(DATABASE_KEY, &[7u8; 32]);
    let opened = open_with(&path, &keychain).unwrap();
    assert_eq!(code_of(&opened).unwrap(), RecoveryCode::of(&key()).as_str());
    drop(opened);
    assert!(adapters::SqliteStore::open(&path, &key()).is_ok());
}

#[test]
fn arquivo_vazio_conta_como_banco_novo() {
    let (_dir, path) = temp_db();
    std::fs::write(&path, b"").unwrap();
    let keychain = Arc::new(FakeKeychain::default());
    let opened = open_with(&path, &keychain).unwrap();
    assert!(code_of(&opened).is_some());
}

#[test]
fn sem_cofre_o_app_nao_abre_e_nao_cria_o_banco() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    keychain.set_unavailable(true);
    assert_eq!(
        open_with(&path, &keychain).err(),
        Some(StartupError::KeychainUnavailable)
    );
    assert!(!path.exists());

    keychain.set_unavailable(false);
    keychain.fail_next_store(DATABASE_KEY);
    assert_eq!(
        open_with(&path, &keychain).err(),
        Some(StartupError::KeychainUnavailable)
    );
    assert!(!path.exists(), "sem chave guardada, nenhum banco é criado");
}

// ---------- recuperação (K2) ----------

#[test]
fn banco_sem_chave_no_cofre_pede_o_codigo() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    let opened = open_with(&path, &keychain).unwrap();
    write_something(&opened);
    let code = code_of(&opened).unwrap();
    drop(opened);

    keychain.remove(DATABASE_KEY);
    assert_eq!(
        open_with(&path, &keychain).err(),
        Some(StartupError::RecoveryNeeded)
    );
    assert!(keychain.raw(DATABASE_KEY).is_none(), "não gera outra chave");

    let recovered = recover_app(&path, &code, keychain.clone(), FixedClock).unwrap();
    assert!(has_something(&recovered));
    assert_eq!(code_of(&recovered), None, "quem digitou o código já o tem");
    drop(recovered);
    let opened = open_with(&path, &keychain).unwrap();
    assert!(has_something(&opened));
}

#[test]
fn codigo_valido_de_outra_chave_nao_vai_ao_cofre() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    drop(open_with(&path, &keychain).unwrap());
    keychain.remove(DATABASE_KEY);
    let other = RecoveryCode::of(&other_key());
    assert_eq!(
        recover_app(&path, other.as_str(), keychain.clone(), FixedClock).err(),
        Some(StartupError::Store(StoreError::WrongKeyOrCorrupt))
    );
    assert!(keychain.raw(DATABASE_KEY).is_none());
}

#[test]
fn codigo_invalido_ou_sem_banco_e_recusado() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    let code = RecoveryCode::of(&key());
    assert_eq!(
        recover_app(&path, code.as_str(), keychain.clone(), FixedClock).err(),
        Some(StartupError::NoDatabase)
    );
    assert!(!path.exists());
    assert_eq!(
        recover_app(&path, "abc", keychain.clone(), FixedClock).err(),
        Some(StartupError::InvalidRecoveryCode)
    );
}

#[test]
fn chave_errada_no_cofre_pede_o_codigo() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    let opened = open_with(&path, &keychain).unwrap();
    let code = code_of(&opened).unwrap();
    drop(opened);
    for wrong in [&[9u8; 32][..], &b"curta"[..]] {
        keychain.put(DATABASE_KEY, wrong);
        assert_eq!(
            open_with(&path, &keychain).err(),
            Some(StartupError::RecoveryNeeded)
        );
    }
    assert!(recover_app(&path, &code, keychain.clone(), FixedClock).is_ok());
}

#[test]
fn chave_malformada_no_cofre_nao_impede_a_chave_pendente() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    drop(open_with(&path, &keychain).unwrap());
    let good = keychain.raw(DATABASE_KEY).unwrap();
    keychain.put(DATABASE_KEY, b"curta");
    keychain.put(DATABASE_KEY_PENDING, &good);
    assert!(open_with(&path, &keychain).is_ok());
    assert_eq!(keychain.raw(DATABASE_KEY), Some(good));
}

// ---------- código novo ----------

#[test]
fn codigo_novo_troca_a_chave_e_invalida_o_antigo() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    let opened = open_with(&path, &keychain).unwrap();
    write_something(&opened);
    let old = code_of(&opened).unwrap();
    opened.database.acknowledge_recovery_code().unwrap();

    let new = opened
        .database
        .new_recovery_code()
        .unwrap()
        .as_str()
        .to_owned();
    assert_ne!(new, old);
    assert_eq!(
        code_of(&opened).as_deref(),
        Some(new.as_str()),
        "mostrado até confirmar"
    );
    assert!(keychain.raw(DATABASE_KEY_PENDING).is_none());
    drop(opened);

    let opened = open_with(&path, &keychain).unwrap();
    assert!(has_something(&opened));
    assert_eq!(code_of(&opened).as_deref(), Some(new.as_str()));
    drop(opened);

    keychain.remove(DATABASE_KEY);
    assert_eq!(
        recover_app(&path, &old, keychain.clone(), FixedClock).err(),
        Some(StartupError::Store(StoreError::WrongKeyOrCorrupt))
    );
    let recovered = recover_app(&path, &new, keychain.clone(), FixedClock).unwrap();
    assert!(has_something(&recovered));
}

#[test]
fn falha_ao_gravar_a_chave_nova_no_cofre_nao_perde_o_banco() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    let opened = open_with(&path, &keychain).unwrap();
    write_something(&opened);
    keychain.fail_next_store(DATABASE_KEY);
    assert_eq!(
        opened.database.new_recovery_code().err(),
        Some(StartupError::KeychainUnavailable)
    );
    drop(opened);

    // A chave nova ficou na vaga pendente e abre o banco; vira a atual.
    let opened = open_with(&path, &keychain).unwrap();
    assert!(has_something(&opened));
    assert!(keychain.raw(DATABASE_KEY_PENDING).is_none());
    let current = keychain.raw(DATABASE_KEY).unwrap();
    let code = code_of(&opened).unwrap();
    assert_eq!(
        code,
        RecoveryCode::of(&DatabaseKey::from_bytes(current.try_into().unwrap())).as_str()
    );
}

#[test]
fn chave_pendente_velha_e_descartada() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    drop(open_with(&path, &keychain).unwrap());
    keychain.put(DATABASE_KEY_PENDING, &[9u8; 32]); // caiu antes do rekey
    let opened = open_with(&path, &keychain).unwrap();
    drop(opened);
    assert!(keychain.raw(DATABASE_KEY_PENDING).is_none());
}

#[test]
fn codigo_novo_com_dados_no_wal_e_reabertura() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    let opened = open_with(&path, &keychain).unwrap();
    for i in 0..50 {
        opened
            .app
            .configure_open_finance(&format!("id{i}"), "s")
            .unwrap();
    }
    opened.database.new_recovery_code().unwrap();
    opened
        .app
        .remove_credential(credentials::CredentialProvider::OpenFinance)
        .unwrap();
    write_something(&opened);
    drop(opened);
    let opened = open_with(&path, &keychain).unwrap();
    assert!(has_something(&opened));
}

// ---------- ponta a ponta ----------

#[test]
fn o_app_aberto_pelo_cofre_guarda_o_segredo_so_no_cofre() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    let opened = open_with(&path, &keychain).unwrap();
    opened
        .app
        .configure_open_finance("client", "SEGREDO")
        .unwrap();
    drop(opened);
    let opened = open_with(&path, &keychain).unwrap();
    assert!(
        opened
            .app
            .credential_status(credentials::CredentialProvider::OpenFinance)
            .unwrap()
            .configured
    );
    let raw = keychain.raw("credential/open-finance").unwrap();
    assert!(String::from_utf8(raw).unwrap().contains("SEGREDO"));
    let _ = keychain.read(&credentials::SecretReference::new(DATABASE_KEY).unwrap());
}

/// O cofre de verdade do sistema. Não roda no CI, que não tem cofre:
/// `cargo test -p adapters -- --ignored`.
#[test]
#[ignore = "usa o cofre do sistema operacional"]
fn cofre_do_sistema_guarda_le_e_apaga() {
    let keychain = adapters::OsKeychain::new("financas-teste").unwrap();
    let reference = credentials::SecretReference::new("teste/segredo").unwrap();
    keychain.store(&reference, b"valor").unwrap();
    assert_eq!(
        keychain
            .read(&reference)
            .unwrap()
            .as_deref()
            .map(Vec::as_slice),
        Some(&b"valor"[..])
    );
    keychain.delete(&reference).unwrap();
    assert!(keychain.read(&reference).unwrap().is_none());
    keychain.delete(&reference).unwrap();
}

// ---------- uma cópia do app por banco (K4) ----------

#[test]
fn duas_copias_na_primeira_abertura_gravam_uma_chave_so() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    keychain.slow_reads(std::time::Duration::from_millis(100));
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| open_with(&path, &keychain));
        let b = s.spawn(|| open_with(&path, &keychain));
        [a.join().unwrap(), b.join().unwrap()]
    });
    let opened: Vec<_> = results.iter().filter_map(|r| r.as_ref().ok()).collect();
    assert_eq!(opened.len(), 1);
    assert!(
        results
            .iter()
            .any(|r| r.as_ref().err() == Some(&StartupError::Store(StoreError::InUse)))
    );
    let stored = keychain.raw(DATABASE_KEY).unwrap();
    assert_eq!(
        code_of(opened[0]).unwrap(),
        RecoveryCode::of(&DatabaseKey::from_bytes(stored.try_into().unwrap())).as_str()
    );
}

#[test]
fn segunda_copia_e_recusada_antes_de_tocar_no_cofre() {
    let (dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    let first = open_with(&path, &keychain).unwrap();
    let code = code_of(&first).unwrap();
    keychain.set_unavailable(true);
    assert_eq!(
        open_with(&path, &keychain).err(),
        Some(StartupError::Store(StoreError::InUse))
    );
    assert_eq!(
        recover_app(&path, &code, keychain.clone(), FixedClock).err(),
        Some(StartupError::Store(StoreError::InUse))
    );
    keychain.set_unavailable(false);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let lock = dir.path().join("financas.db.lock");
        let mode = std::fs::metadata(&lock).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    drop(first);
    assert!(open_with(&path, &keychain).is_ok(), "a trava sai com o app");
}

// ---------- segredo que sobrou (C5) ----------

#[test]
fn segredo_sem_registro_e_apagado_na_abertura() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    drop(open_with(&path, &keychain).unwrap());
    keychain.put("credential/open-finance", b"id\nsobrou");
    drop(open_with(&path, &keychain).unwrap());
    assert!(keychain.raw("credential/open-finance").is_none());
}

#[test]
fn segredo_com_registro_fica_na_abertura() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    write_something(&open_with(&path, &keychain).unwrap());
    let opened = open_with(&path, &keychain).unwrap();
    assert!(keychain.raw("credential/open-finance").is_some());
    assert!(has_something(&opened));
}

#[test]
fn a_chave_antiga_do_claude_sai_do_cofre_na_abertura_cr2() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    write_something(&open_with(&path, &keychain).unwrap());
    keychain.put("credential/claude-api", b"sk-ant-x");
    let opened = open_with(&path, &keychain).unwrap();
    assert!(keychain.raw("credential/claude-api").is_none());
    assert!(has_something(&opened), "o Open Finance continua");
}

#[test]
fn a_trava_dura_enquanto_o_app_estiver_aberto() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    let Opened { app, database } = open_with(&path, &keychain).unwrap();
    database.acknowledge_recovery_code().unwrap();
    drop(database); // a inicialização entrega só o app à interface
    keychain.set_unavailable(true);
    assert_eq!(
        open_with(&path, &keychain).err(),
        Some(StartupError::Store(StoreError::InUse))
    );
    keychain.set_unavailable(false);
    drop(app);
    assert!(open_with(&path, &keychain).is_ok());
}
