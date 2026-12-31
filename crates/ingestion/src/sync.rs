//! Comando **SyncOpenFinance** (I1): busca na fonte e importa.
//!
//! - Cada Aggregate é gravado na sua própria transação (`AGENTS.md`), e os
//!   eventos entram numa outbox única, na ordem do D2: datas corrigidas (HR4),
//!   transações (da mais antiga para a mais nova), reclassificações e nomes de
//!   contraparte completados (CP2), depois contas, cartões e posições.
//! - Tudo o que vem da fonte é validado; um item inválido é descartado e
//!   contado, sem travar o resto.
//! - Repetir a sincronização não duplica nada (hash e "só publica se mudou").

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use rust_decimal::Decimal;
use time::{Date, Duration, OffsetDateTime, UtcOffset};

use crate::category_rule::{CategoryRules, apply_category_rules};
use crate::error::RepositoryError;
use crate::internal_transfer::{ClassificationInput, PairCandidate, classify, find_internal_pair};
use crate::repository::{
    AccountRepository, CardRepository, CategoryRuleRepository, InvestmentPositionRepository,
    TransactionRepository,
};
use crate::transaction::{Classification, NewTransaction, TransactionHash, TransactionSource};
use crate::{
    Account, AccountId, AccountKind, AssetClass, Card, CardId, FetchedPosition, FutureInstallment,
    InvestmentPosition, InvestmentPositionId, Money, Transaction, TransactionId,
};

/// Limite de defesa: uma resposta maior que isto é recusada inteira.
const MAX_ITEMS_PER_KIND: usize = 20_000;
/// Janela de busca de pares já importados (I3).
const PAIR_WINDOW_DAYS: i64 = 2;

/// Porta da fonte de dados do Open Finance (o adaptador do Pluggy a implementa).
pub trait OpenFinanceSource {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError>;
}

/// Erros da fonte. Não carregam mensagem: uma resposta de erro pode conter
/// dados sensíveis ou segredos, e o erro pode acabar num log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceError {
    Unavailable,
    Unauthorized,
    InvalidResponse,
    /// A conexão com o banco venceu ou espera uma ação da usuária na fonte
    /// (no Meu Pluggy, a autorização dura 1 ano; PL2).
    ConnectionExpired,
}

/// O que a fonte devolve, ainda sem validação. Valores já com o sinal do
/// domínio: saída negativa, entrada positiva (I4b).
#[derive(Clone, Default)]
pub struct SourceSnapshot {
    pub accounts: Vec<SourceAccount>,
    pub cards: Vec<SourceCard>,
    pub transactions: Vec<SourceTransaction>,
    /// `None`: as posições não foram buscadas (ou a busca falhou), e nada é
    /// zerado. `Some(lista)`: a lista completa; o que faltar virou zero (I7).
    pub positions: Option<Vec<SourcePosition>>,
    /// Quando a fonte leu o banco pela última vez, se ela informa (EX3).
    pub updated_at: Option<OffsetDateTime>,
    /// Pelo id da transação, o dia em UTC, se não é o de São Paulo: ela pode
    /// estar gravada com ele (HR3).
    pub former_dates: BTreeMap<String, Date>,
}

#[derive(Clone)]
pub struct SourceAccount {
    pub id: String,
    pub name: String,
    pub kind: AccountKind,
    pub balance: Decimal,
    pub currency: String,
}

#[derive(Clone)]
pub struct SourceCard {
    pub id: String,
    pub name: String,
    pub open_bill: Decimal,
    pub currency: String,
    /// As pendentes com data depois de hoje: a lista completa (PI1).
    pub future_installments: Vec<SourceInstallment>,
}

#[derive(Clone)]
pub struct SourceInstallment {
    pub date: Date,
    pub amount: Decimal,
    pub currency: String,
    pub description: String,
    pub category: Option<String>,
}

#[derive(Clone)]
pub struct SourceTransaction {
    pub id: String,
    /// Exatamente um de `account_id` e `card_id` deve vir preenchido.
    pub account_id: Option<String>,
    pub card_id: Option<String>,
    pub date: Date,
    pub amount: Decimal,
    pub currency: String,
    pub description: String,
    pub category: Option<String>,
    /// `Some(true)`: a contraparte é o próprio usuário (mesmo CPF).
    pub counterparty_is_self: Option<bool>,
    /// Quem pagou (numa entrada) ou recebeu (numa saída), sem conferência (CP1).
    pub counterparty_name: Option<String>,
}

#[derive(Clone)]
pub struct SourcePosition {
    pub id: String,
    pub asset_name: String,
    pub ticker: Option<String>,
    pub quantity: Decimal,
    pub value: Decimal,
    /// O valor aplicado, se a fonte o informa (CX6).
    pub applied: Option<Decimal>,
    /// A classe, se a fonte a informa (AC2).
    pub asset_class: Option<AssetClass>,
    pub currency: String,
}

// Debug sem valores nem descrições (C3).
macro_rules! redacted_debug {
    ($($ty:ident),+) => {$(
        impl fmt::Debug for $ty {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_struct(stringify!($ty)).finish_non_exhaustive()
            }
        }
    )+};
}
redacted_debug!(
    SourceSnapshot,
    SourceAccount,
    SourceCard,
    SourceInstallment,
    SourceTransaction,
    SourcePosition
);

/// Resumo de uma sincronização, para a tela: contagens e a data da fonte.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SyncReport {
    pub imported: usize,
    pub duplicates: usize,
    pub reclassified: usize,
    /// Transações já gravadas que ganharam o nome da contraparte (CP2).
    pub identified: usize,
    /// Transações já gravadas que passaram para o dia certo (HR4).
    pub dates_corrected: usize,
    pub rejected: usize,
    /// Quando a fonte leu o banco pela última vez (EX3).
    pub source_updated_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncError {
    Source(SourceError),
    Repository(RepositoryError),
}

impl From<RepositoryError> for SyncError {
    fn from(e: RepositoryError) -> Self {
        Self::Repository(e)
    }
}

struct Pending {
    new: NewTransaction,
    classification: Classification,
}

/// Uma transação já gravada que a fonte trouxe com o nome da contraparte.
struct Naming {
    transaction_id: TransactionId,
    hash: TransactionHash,
    name: String,
}

/// As transações da fonte, separadas pelo que falta fazer com elas.
struct Prepared {
    pending: Vec<Pending>,
    /// Duplicatas que vieram com o nome da contraparte (CP2).
    namings: Vec<Naming>,
    /// Já gravadas que as regras de hoje dizem que são internas (RV2).
    now_internal: Vec<TransactionId>,
}

pub fn sync_open_finance<S, R>(
    source: &S,
    store: &R,
    now: OffsetDateTime,
) -> Result<SyncReport, SyncError>
where
    S: OpenFinanceSource + ?Sized,
    R: TransactionRepository
        + AccountRepository
        + CardRepository
        + CategoryRuleRepository
        + InvestmentPositionRepository
        + ?Sized,
{
    let snapshot = source.fetch().map_err(SyncError::Source)?;
    if too_large(&snapshot) {
        return Err(SyncError::Source(SourceError::InvalidResponse));
    }
    let mut report = SyncReport {
        source_updated_at: snapshot.updated_at,
        ..SyncReport::default()
    };

    let accounts = validate_accounts(&snapshot.accounts, &mut report);
    let cards = validate_cards(&snapshot.cards, &mut report);
    let snapshot_accounts: BTreeSet<AccountId> =
        accounts.iter().map(|(id, _)| id.clone()).collect();
    let snapshot_cards: BTreeSet<CardId> = cards.iter().map(|(id, _)| id.clone()).collect();
    let known = |source: &TransactionSource| -> Result<bool, RepositoryError> {
        Ok(match source {
            TransactionSource::Account(id) => {
                snapshot_accounts.contains(id) || store.account_by_id(id)?.is_some()
            }
            TransactionSource::Card(id) => {
                snapshot_cards.contains(id) || store.card_by_id(id)?.is_some()
            }
        })
    };

    // Antes da deduplicação, que compara com as datas gravadas.
    correct_dates(&snapshot, store, now, &mut report)?;
    let Prepared {
        mut pending,
        namings,
        now_internal,
    } = prepare_transactions(&snapshot, known, store, now, &mut report)?;

    // Pares entre contas próprias, nesta sincronização e com as anteriores.
    let to_reclassify = pair_internal_transfers(&mut pending, store, now_internal)?;

    let rules = CategoryRules::load(store)?;
    // Antes de trocar as parcelas dos cartões pelas novas (BC10).
    let known_cards = store.all_cards()?;
    save_transactions(pending, &rules, &known_cards, store, now, &mut report)?;
    save_reclassified(to_reclassify, store, now, &mut report)?;
    // Depois das reclassificações: o evento leva a marca interna final.
    save_identified(namings, store, now, &mut report)?;
    save_accounts(accounts, store, now, &mut report)?;
    save_cards(cards, store, now, &mut report)?;
    if let Some(positions) = &snapshot.positions {
        save_positions(positions, store, now, &mut report)?;
    }
    // As já gravadas: completa o que uma falha ou uma regra criada durante a
    // sincronização deixou para trás (RN2).
    apply_category_rules(store, now)?;
    Ok(report)
}

/// Passa para o dia certo as transações gravadas com o dia em UTC (HR4). Da
/// mais antiga para a mais nova: a primeira de duas iguais libera o hash da
/// segunda.
fn correct_dates<R>(
    snapshot: &SourceSnapshot,
    store: &R,
    now: OffsetDateTime,
    report: &mut SyncReport,
) -> Result<(), RepositoryError>
where
    R: TransactionRepository + ?Sized,
{
    let mut shifted: Vec<(&SourceTransaction, Date)> = snapshot
        .transactions
        .iter()
        .filter_map(|t| Some((t, *snapshot.former_dates.get(&t.id)?)))
        .collect();
    shifted.sort_by_key(|(t, _)| t.date);
    for (raw, former_date) in shifted {
        let Ok(id) = TransactionId::new(&raw.id) else {
            continue;
        };
        let Some(mut tx) = store
            .transaction_by_id(&id)?
            .filter(|tx| tx.date() == former_date)
        else {
            continue;
        };
        tx.correct_date(raw.date, now);
        match TransactionRepository::save(store, &mut tx) {
            Ok(()) => report.dates_corrected = report.dates_corrected.saturating_add(1),
            // O dia certo já tem uma transação igual.
            Err(RepositoryError::AlreadyExists) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// O hash com que a transação já está gravada: o de hoje ou o do dia em UTC
/// (HR3).
fn stored_hash<R: TransactionRepository + ?Sized>(
    draft: &Transaction,
    former_date: Option<Date>,
    store: &R,
) -> Result<Option<TransactionHash>, RepositoryError> {
    if store.contains_hash(draft.hash())? {
        return Ok(Some(draft.hash().clone()));
    }
    let Some(former_date) = former_date else {
        return Ok(None);
    };
    let former = TransactionHash::of(former_date, &draft.amount(), draft.description());
    Ok(store.contains_hash(&former)?.then_some(former))
}

/// Valida e deduplica, da mais antiga para a mais nova, e aplica as regras que
/// dependem só da própria transação.
fn prepare_transactions<R>(
    snapshot: &SourceSnapshot,
    known: impl Fn(&TransactionSource) -> Result<bool, RepositoryError>,
    store: &R,
    now: OffsetDateTime,
    report: &mut SyncReport,
) -> Result<Prepared, RepositoryError>
where
    R: TransactionRepository + ?Sized,
{
    let mut ordered: Vec<&SourceTransaction> = snapshot.transactions.iter().collect();
    ordered.sort_by_key(|t| t.date);
    let mut pending: Vec<Pending> = Vec::new();
    let mut namings: Vec<Naming> = Vec::new();
    let mut now_internal: Vec<TransactionId> = Vec::new();
    let mut seen_hashes = BTreeSet::new();
    for raw in ordered {
        let new = match to_new_transaction(raw) {
            Some(new) if known(&new.source)? => new,
            _ => {
                report.rejected = report.rejected.saturating_add(1);
                continue;
            }
        };
        // O próprio Aggregate valida e calcula o hash: a regra fica num lugar só.
        let Ok(draft) = Transaction::import(new.clone(), Classification::default(), now) else {
            report.rejected = report.rejected.saturating_add(1);
            continue;
        };
        let hash = draft.hash().clone();
        let classification = classify(&ClassificationInput {
            source: &new.source,
            amount: new.amount,
            description: &new.description,
            category: &new.category,
            counterparty_is_self: raw.counterparty_is_self,
        });
        if seen_hashes.contains(&hash) {
            report.duplicates = report.duplicates.saturating_add(1);
            continue;
        }
        let former_date = snapshot.former_dates.get(&raw.id).copied();
        if let Some(hash) = stored_hash(&draft, former_date, store)? {
            report.duplicates = report.duplicates.saturating_add(1);
            if became_internal(&new.transaction_id, &hash, classification, store)? {
                now_internal.push(new.transaction_id.clone());
            }
            if let Some(name) = &new.counterparty_name {
                namings.push(Naming {
                    transaction_id: new.transaction_id.clone(),
                    hash,
                    name: name.clone(),
                });
            }
            continue;
        }
        seen_hashes.insert(hash);
        pending.push(Pending {
            new,
            classification,
        });
    }
    Ok(Prepared {
        pending,
        namings,
        now_internal,
    })
}

/// A transação já gravada, de mesmo id e mesmo hash, não era interna e as
/// regras de hoje dizem que é (RV2). Um saque fica como está: marcá-lo mudaria
/// a carteira de dias passados.
fn became_internal<R: TransactionRepository + ?Sized>(
    id: &TransactionId,
    hash: &TransactionHash,
    classification: Classification,
    store: &R,
) -> Result<bool, RepositoryError> {
    if !classification.is_internal_transfer || classification.is_cash_withdrawal {
        return Ok(false);
    }
    Ok(store
        .transaction_by_id(id)?
        .is_some_and(|stored| stored.hash() == hash && !stored.is_internal_transfer()))
}

fn save_transactions<R>(
    pending: Vec<Pending>,
    rules: &CategoryRules,
    known_cards: &[Card],
    store: &R,
    now: OffsetDateTime,
    report: &mut SyncReport,
) -> Result<(), RepositoryError>
where
    R: TransactionRepository + ?Sized,
{
    for mut p in pending {
        // Depois da marca interna, que olha a categoria da fonte (RN2).
        if p.new.amount.is_negative()
            && !p.classification.is_internal_transfer
            && let Some(category) = rules.category_for(&p.new.description)
        {
            p.new.category = category.to_owned();
        }
        let mut tx = match Transaction::import(p.new, p.classification, now) {
            Ok(tx) => tx,
            Err(_) => {
                report.rejected = report.rejected.saturating_add(1);
                continue;
            }
        };
        if is_published_installment(&tx, known_cards) {
            tx.arrives_from_future_installments();
        }
        match TransactionRepository::add(store, &mut tx) {
            Ok(()) => report.imported = report.imported.saturating_add(1),
            // Outra sincronização gravou o mesmo hash ao mesmo tempo.
            Err(RepositoryError::AlreadyExists) => {
                report.duplicates = report.duplicates.saturating_add(1);
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn is_published_installment(tx: &Transaction, cards: &[Card]) -> bool {
    let TransactionSource::Card(id) = tx.source() else {
        return false;
    };
    cards
        .iter()
        .find(|c| c.card_id() == id)
        .is_some_and(|c| c.has_published_installment(tx.date(), tx.amount(), tx.description()))
}

/// Transações já gravadas que passaram a ser internas (I3, RV2).
fn save_reclassified<R>(
    ids: Vec<TransactionId>,
    store: &R,
    now: OffsetDateTime,
    report: &mut SyncReport,
) -> Result<(), RepositoryError>
where
    R: TransactionRepository + ?Sized,
{
    for id in ids {
        let Some(mut tx) = store.transaction_by_id(&id)? else {
            continue;
        };
        if tx.is_internal_transfer() {
            continue;
        }
        // Marcar como interna não tem caso de erro.
        let _ = tx.correct_internal_transfer(true, now);
        TransactionRepository::save(store, &mut tx)?;
        report.reclassified = report.reclassified.saturating_add(1);
    }
    Ok(())
}

/// Completa o nome da contraparte das transações já gravadas (CP2): só a de
/// mesmo id e mesmo hash, e só se ainda não tem nome.
fn save_identified<R>(
    namings: Vec<Naming>,
    store: &R,
    now: OffsetDateTime,
    report: &mut SyncReport,
) -> Result<(), RepositoryError>
where
    R: TransactionRepository + ?Sized,
{
    for n in namings {
        let Some(mut tx) = store.transaction_by_id(&n.transaction_id)? else {
            continue;
        };
        if tx.hash() != &n.hash || tx.counterparty_name().is_some() {
            continue;
        }
        tx.identify_counterparty(&n.name, now);
        if tx.counterparty_name().is_none() {
            continue;
        }
        TransactionRepository::save(store, &mut tx)?;
        report.identified = report.identified.saturating_add(1);
    }
    Ok(())
}

/// Limite de defesa contra uma resposta grande demais.
fn too_large(snapshot: &SourceSnapshot) -> bool {
    [
        snapshot.accounts.len(),
        snapshot.cards.len(),
        snapshot.transactions.len(),
        snapshot.positions.as_ref().map_or(0, Vec::len),
    ]
    .into_iter()
    .chain(snapshot.cards.iter().map(|c| c.future_installments.len()))
    .any(|n| n > MAX_ITEMS_PER_KIND)
}

/// Converte o que veio da fonte; `None` se algo é inválido.
fn to_new_transaction(raw: &SourceTransaction) -> Option<NewTransaction> {
    let source = match (&raw.account_id, &raw.card_id) {
        (Some(a), None) => TransactionSource::Account(AccountId::new(a).ok()?),
        (None, Some(c)) => TransactionSource::Card(CardId::new(c).ok()?),
        _ => return None,
    };
    Some(NewTransaction {
        transaction_id: TransactionId::new(&raw.id).ok()?,
        source,
        date: raw.date,
        amount: Money::new(raw.amount, &raw.currency).ok()?,
        description: raw.description.clone(),
        category: raw.category.clone().unwrap_or_default(),
        counterparty_is_self: raw.counterparty_is_self,
        counterparty_name: raw.counterparty_name.clone(),
    })
}

fn pair_candidate(p: &Pending) -> Option<PairCandidate> {
    match &p.new.source {
        TransactionSource::Account(account_id) => Some(PairCandidate {
            transaction_id: p.new.transaction_id.clone(),
            account_id: account_id.clone(),
            date: p.new.date,
            amount: p.new.amount,
        }),
        TransactionSource::Card(_) => None,
    }
}

fn can_pair(p: &Pending) -> bool {
    !p.classification.is_internal_transfer && p.new.counterparty_is_self != Some(false)
}

/// Marca os pares entre contas próprias (I3). Recebe em `to_reclassify` as já
/// gravadas que não podem mais formar par (RV2) e a devolve com as que
/// passaram a ser internas aqui.
///
/// Um par só vale se cada lado for o melhor candidato do outro: um empate
/// visto de qualquer um dos lados não marca nada.
fn pair_internal_transfers<R: TransactionRepository + ?Sized>(
    pending: &mut [Pending],
    store: &R,
    mut to_reclassify: Vec<TransactionId>,
) -> Result<Vec<TransactionId>, RepositoryError> {
    for i in 0..pending.len() {
        let Some(me) = pending
            .get(i)
            .filter(|p| can_pair(p))
            .and_then(pair_candidate)
        else {
            continue;
        };
        let (pool, stored) = pair_pool(pending, store, me.date, &to_reclassify)?;
        let Some(partner) = find_internal_pair(&me, &pool)
            .and_then(|id| pool.iter().find(|c| c.transaction_id == id).cloned())
        else {
            continue;
        };
        let (partner_pool, _) = pair_pool(pending, store, partner.date, &to_reclassify)?;
        if find_internal_pair(&partner, &partner_pool).as_ref() != Some(&me.transaction_id) {
            continue;
        }

        if let Some(p) = pending.get_mut(i) {
            p.classification.is_internal_transfer = true;
        }
        if stored.contains(&partner.transaction_id) {
            to_reclassify.push(partner.transaction_id);
        } else if let Some(p) = pending
            .iter_mut()
            .find(|p| p.new.transaction_id == partner.transaction_id)
        {
            p.classification.is_internal_transfer = true;
        }
    }
    Ok(to_reclassify)
}

/// Candidatos a par perto de `around`: as transações novas que ainda podem
/// formar par e as já gravadas que não são internas, não são de outra pessoa
/// e não viraram par nesta sincronização.
fn pair_pool<R: TransactionRepository + ?Sized>(
    pending: &[Pending],
    store: &R,
    around: Date,
    already_paired: &[TransactionId],
) -> Result<(Vec<PairCandidate>, BTreeSet<TransactionId>), RepositoryError> {
    let window = Duration::days(PAIR_WINDOW_DAYS);
    let from = around.checked_sub(window).unwrap_or(around);
    let to = around.checked_add(window).unwrap_or(around);

    let mut pool: Vec<PairCandidate> = pending
        .iter()
        .filter(|p| can_pair(p))
        .filter_map(pair_candidate)
        .collect();
    let mut stored = BTreeSet::new();
    for t in store.transactions_between(from, to)? {
        let eligible = !t.is_internal_transfer()
            && t.counterparty_is_self() != Some(false)
            && !already_paired.contains(t.transaction_id());
        if let (true, TransactionSource::Account(account_id)) = (eligible, t.source()) {
            pool.push(PairCandidate {
                transaction_id: t.transaction_id().clone(),
                account_id: account_id.clone(),
                date: t.date(),
                amount: t.amount(),
            });
            stored.insert(t.transaction_id().clone());
        }
    }
    Ok((pool, stored))
}

fn validate_accounts(
    raw: &[SourceAccount],
    report: &mut SyncReport,
) -> Vec<(AccountId, (String, AccountKind, Money))> {
    raw.iter()
        .filter_map(|a| {
            let parsed = (|| {
                let name = crate::text::required(&a.name, 100).ok()?;
                Some((
                    AccountId::new(&a.id).ok()?,
                    (name, a.kind, Money::new(a.balance, &a.currency).ok()?),
                ))
            })();
            if parsed.is_none() {
                report.rejected = report.rejected.saturating_add(1);
            }
            parsed
        })
        .collect()
}

/// Um cartão conferido, pronto para gravar.
struct FetchedCard {
    name: String,
    open_bill: Money,
    future_installments: Vec<FutureInstallment>,
}

fn validate_installments(
    raw: &[SourceInstallment],
    report: &mut SyncReport,
) -> Vec<FutureInstallment> {
    raw.iter()
        .filter_map(|i| {
            let parsed = Money::new(i.amount, &i.currency).ok().and_then(|amount| {
                let category = i.category.as_deref().unwrap_or_default();
                FutureInstallment::new(i.date, amount, &i.description, category).ok()
            });
            if parsed.is_none() {
                report.rejected = report.rejected.saturating_add(1);
            }
            parsed
        })
        .collect()
}

fn validate_cards(raw: &[SourceCard], report: &mut SyncReport) -> Vec<(CardId, FetchedCard)> {
    raw.iter()
        .filter_map(|c| {
            let parsed = (|| {
                let name = crate::text::required(&c.name, 100).ok()?;
                let open_bill = Money::new(c.open_bill, &c.currency).ok()?;
                Some((
                    CardId::new(&c.id).ok()?,
                    FetchedCard {
                        name,
                        open_bill,
                        future_installments: validate_installments(&c.future_installments, report),
                    },
                ))
            })();
            if parsed.is_none() {
                report.rejected = report.rejected.saturating_add(1);
            }
            parsed
        })
        .collect()
}

fn save_accounts<R: AccountRepository + ?Sized>(
    accounts: Vec<(AccountId, (String, AccountKind, Money))>,
    store: &R,
    now: OffsetDateTime,
    report: &mut SyncReport,
) -> Result<(), SyncError> {
    for (id, (name, kind, balance)) in accounts {
        let result = match store.account_by_id(&id)? {
            Some(mut account) => match account.update_from_source(&name, kind, balance, now) {
                Ok(()) => AccountRepository::save(store, &mut account),
                Err(_) => {
                    report.rejected = report.rejected.saturating_add(1);
                    continue;
                }
            },
            None => match Account::fetched(id, &name, kind, balance, now) {
                Ok(mut account) => AccountRepository::add(store, &mut account),
                Err(_) => {
                    report.rejected = report.rejected.saturating_add(1);
                    continue;
                }
            },
        };
        result?;
    }
    Ok(())
}

fn save_cards<R: CardRepository + ?Sized>(
    cards: Vec<(CardId, FetchedCard)>,
    store: &R,
    now: OffsetDateTime,
    report: &mut SyncReport,
) -> Result<(), SyncError> {
    for (id, fetched) in cards {
        let FetchedCard {
            name,
            open_bill,
            future_installments,
        } = fetched;
        let result = match store.card_by_id(&id)? {
            Some(mut card) => match card.update_from_source(&name, open_bill, now) {
                Ok(()) => {
                    card.replace_future_installments(future_installments);
                    CardRepository::save(store, &mut card)
                }
                Err(_) => {
                    report.rejected = report.rejected.saturating_add(1);
                    continue;
                }
            },
            None => match Card::fetched(id, &name, open_bill, now) {
                Ok(mut card) => {
                    card.replace_future_installments(future_installments);
                    CardRepository::add(store, &mut card)
                }
                Err(_) => {
                    report.rejected = report.rejected.saturating_add(1);
                    continue;
                }
            },
        };
        result?;
    }
    Ok(())
}

fn save_positions<R: InvestmentPositionRepository + ?Sized>(
    raw: &[SourcePosition],
    store: &R,
    now: OffsetDateTime,
    report: &mut SyncReport,
) -> Result<(), SyncError> {
    let mut present = BTreeSet::new();
    for p in raw {
        let Ok(id) = InvestmentPositionId::new(&p.id) else {
            report.rejected = report.rejected.saturating_add(1);
            continue;
        };
        // Veio da fonte, mesmo que inválida agora: não sumiu, não é zerada.
        present.insert(id.clone());
        let Ok(value) = Money::new(p.value, &p.currency) else {
            report.rejected = report.rejected.saturating_add(1);
            continue;
        };
        let applied = match p.applied.map(|a| Money::new(a, &p.currency)).transpose() {
            Ok(applied) => applied,
            Err(_) => {
                report.rejected = report.rejected.saturating_add(1);
                continue;
            }
        };
        let reading = FetchedPosition {
            asset_name: &p.asset_name,
            ticker: p.ticker.as_deref().unwrap_or(""),
            quantity: p.quantity,
            value,
            applied,
            asset_class: p.asset_class,
        };
        let result = match store.position_by_id(&id)? {
            Some(mut pos) => match pos.update_from(&reading, now) {
                Ok(()) => InvestmentPositionRepository::save(store, &mut pos),
                Err(_) => {
                    report.rejected = report.rejected.saturating_add(1);
                    continue;
                }
            },
            None => match InvestmentPosition::fetched_from(id.clone(), &reading, now) {
                Ok(mut pos) => InvestmentPositionRepository::add(store, &mut pos),
                Err(_) => {
                    report.rejected = report.rejected.saturating_add(1);
                    continue;
                }
            },
        };
        result?;
    }
    // I7, CX1: posição que não veio mais conta um dia em falta.
    let day = now.to_offset(UtcOffset::UTC).date();
    for mut pos in store.all_positions()? {
        if !present.contains(pos.investment_position_id()) {
            pos.mark_missing(day, now);
            InvestmentPositionRepository::save(store, &mut pos)?;
        }
    }
    Ok(())
}
