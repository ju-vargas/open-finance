//! A fachada do app.

use std::sync::Arc;

use ::avatar::AvatarRepository;
use ::avatar::in_memory::InMemoryAvatarRepository;
use credentials::in_memory::{InMemoryCredentialRepository, InMemoryKeychain};
use credentials::{CredentialRepository, Keychain};

use ai_advisor::in_memory::{InMemoryAnalysisRequestRepository, InMemoryConversationRepository};
use ai_advisor::{AnalysisRequestRepository, ConversationRepository};
use daily_limit::in_memory::{
    InMemoryBillCeilingRepository, InMemoryDailyLimitRepository, InMemorySpendingCategoryRepository,
};
use daily_limit::{BillCeilingRepository, DailyLimitRepository, SpendingCategoryRepository};
use goals::in_memory::InMemoryGoalsStore;
use ingestion::in_memory::InMemoryIngestionStore;
use ingestion::{
    AccountRepository, CardRepository, CashExpenseRepository, CategoryRuleRepository,
    InvestmentPositionRepository, OpenFinanceSource, SourceError, SyncError, TransactionRepository,
};
use rust_decimal::Decimal;
use serde::Serialize;
use wealth::in_memory::{InMemoryRetirementPlanRepository, InMemoryWealthRepository};
use wealth::{RetirementPlanRepository, WealthRepository};

use crate::avatar_link::DailyLimitEventLog;
use crate::clock::Clock;
use crate::conversation::AssistantError;
use crate::delivery::{DeliveryStore, DispatchReport, Dispatcher, EventLog, Refusal, Targets};
use crate::goals_link::{
    GoalsSettings, GoalsStorage, InMemoryGoalsSettings, InMemoryTieStore, TieStore,
};
use crate::months::current_daily_limit;
use crate::open_finance::{ConnectionSettings, InMemoryConnectionSettings};
use crate::query::TodayLimitView;
use crate::suggestions::{DismissedSuggestions, InMemoryDismissedSuggestions};

/// Erros que a interface vê: sem mensagens nem dados da fonte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AppError {
    SourceUnavailable,
    SourceUnauthorized,
    SourceInvalidResponse,
    StorageUnavailable,
    /// Credencial vazia, longa demais, com espaço ou caractere de controle.
    InvalidCredential,
    /// O cofre do sistema não respondeu ou recusou o acesso.
    KeychainUnavailable,
    /// A credencial está registrada, mas sumiu do cofre: configure de novo.
    CredentialMissing,
    /// Id de conexão do Meu Pluggy fora do formato, ou conexões demais (PL1).
    InvalidConnection,
    /// Nenhuma conexão do Meu Pluggy informada (PL1).
    NoConnections,
    /// A conexão venceu ou espera uma ação no Meu Pluggy (PL2).
    ConnectionExpired,
    /// Gasto em dinheiro recusado pelas regras do I9 (AP6).
    InvalidExpense,
    /// O gasto não existe mais ou deixou de contar como gasto (TC1).
    UnknownExpense,
    InvalidCategory,
    InvalidNote,
    /// O nome não identifica uma loja, como um Pix (RN1).
    InvalidCategoryRule,
    /// Dia fora de 1 a 31, ou fechamento igual ao vencimento (BC5).
    InvalidBillingCycle,
    /// Teto negativo ou que não é um valor (BC15).
    InvalidBillCeiling,
    InvalidPurchase,
    /// Teto acima do automático (BC15).
    CeilingAboveAutomatic,
    /// O cartão não existe (BC5).
    UnknownCard,
    /// Receita esperada recusada pelas regras do D6 (AP6).
    InvalidIncome,
    /// Valor negativo para a carteira (AP2).
    InvalidWalletAmount,
    /// A receita esperada não existe mais (AP6).
    UnknownIncome,
    /// Caixinha recusada pelas regras do Goals (G11, G9), inclusive encerrada.
    InvalidSavingsBox,
    /// Conta fixa recusada pelas regras do Goals (G11, G9), inclusive removida.
    InvalidFixedBill,
    UnknownSavingsBox,
    UnknownFixedBill,
    /// Rendimento zero ou que deixaria o guardado negativo (G14).
    InvalidYield,
    /// Já existe um item com esse id (formulário enviado duas vezes).
    DuplicateId,
    /// O empate não existe mais: já foi escolhido ou descartado (GW5).
    UnknownTie,
    /// A escolha não é um dos candidatos ou não serve mais (GW5).
    TieChoiceRefused,
    /// Dia padrão do aporte fora de 1 a 31 (GW6).
    InvalidContributionDay,
    /// Chave de sugestão vazia, longa demais ou com caractere de controle (SG8).
    InvalidSuggestion,
    /// Grupo do banco recusado: partes acima do total, caixinha repetida,
    /// encerrada ou que já segue outro grupo (CX10).
    InvalidSavingsGroup,
    UnknownSavingsGroup,
    /// O movimento não está sem caixinha, ou a caixinha o recusou (CX10).
    GroupMovementRefused,
    /// Mover entre o "fora" e a caixinha foi recusado (MV3).
    ShareMoveRefused,
    /// Questionário recusado pelas regras do RP3, ou contas que estourariam
    /// (RP4).
    InvalidRetirementQuestionnaire,
    /// Ainda não há plano de aposentadoria para recalcular (RP9).
    UnknownRetirementPlan,
    /// Não há dados para o tipo de pedido à IA (AI4, AI11).
    NothingToAnalyze,
    /// A resposta colada é vazia, longa demais ou tem caractere de controle
    /// (AI5).
    InvalidAnalysisAnswer,
    /// O pedido à IA não existe, ou saiu dos últimos 20 (AI7, AI11).
    UnknownAnalysisRequest,
    /// Pergunta ao Claude vazia, longa demais ou com caractere de controle (CC2).
    InvalidQuestion,
    /// A pergunta tem um dado pessoal: documento, cartão, telefone, e-mail ou
    /// outro número longo (CC3, CC7).
    IdentifierInQuestion,
    /// A conversa chegou a 20 perguntas (CC2).
    ConversationFull,
    /// O Claude Code não respondeu (CC4).
    Assistant(AssistantError),
}

pub(crate) fn unavailable<E>(_: E) -> AppError {
    AppError::StorageUnavailable
}

/// Um valor em reais como a tela o recebe: "1234.50".
pub(crate) fn two_places(amount: Decimal) -> String {
    format!("{amount:.2}")
}

impl From<SyncError> for AppError {
    fn from(e: SyncError) -> Self {
        match e {
            SyncError::Source(SourceError::Unavailable) => Self::SourceUnavailable,
            SyncError::Source(SourceError::Unauthorized) => Self::SourceUnauthorized,
            SyncError::Source(SourceError::InvalidResponse) => Self::SourceInvalidResponse,
            SyncError::Source(SourceError::ConnectionExpired) => Self::ConnectionExpired,
            SyncError::Repository(_) => Self::StorageUnavailable,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SyncSummary {
    pub imported: usize,
    pub duplicates: usize,
    pub reclassified: usize,
    pub rejected: usize,
}

/// Tudo o que o Ingestion precisa guardar, mais a sua outbox.
pub trait IngestionStorage:
    TransactionRepository
    + CashExpenseRepository
    + CategoryRuleRepository
    + AccountRepository
    + CardRepository
    + InvestmentPositionRepository
    + EventLog
    + Send
    + Sync
{
}

impl<T> IngestionStorage for T where
    T: TransactionRepository
        + CashExpenseRepository
        + CategoryRuleRepository
        + AccountRepository
        + CardRepository
        + InvestmentPositionRepository
        + EventLog
        + Send
        + Sync
        + ?Sized
{
}

pub struct App<C: Clock> {
    pub(crate) clock: C,
    pub(crate) ingestion: Arc<dyn IngestionStorage>,
    pub(crate) daily_limits: Arc<dyn DailyLimitRepository + Send + Sync>,
    daily_limit_log: Arc<dyn DailyLimitEventLog>,
    pub(crate) avatars: Arc<dyn AvatarRepository + Send + Sync>,
    pub(crate) categories: Arc<dyn SpendingCategoryRepository + Send + Sync>,
    pub(crate) bill_ceilings: Arc<dyn BillCeilingRepository + Send + Sync>,
    dispatcher: Dispatcher,
    pub(crate) goals: Arc<dyn GoalsStorage>,
    pub(crate) ties: Arc<dyn TieStore>,
    pub(crate) goals_settings: Arc<dyn GoalsSettings>,
    pub(crate) dismissed: Arc<dyn DismissedSuggestions>,
    pub(crate) credentials: Arc<dyn CredentialRepository + Send + Sync>,
    pub(crate) keychain: Arc<dyn Keychain + Send + Sync>,
    pub(crate) connections: Arc<dyn ConnectionSettings>,
    pub(crate) wealth: Arc<dyn WealthRepository + Send + Sync>,
    pub(crate) retirement: Arc<dyn RetirementPlanRepository + Send + Sync>,
    pub(crate) analysis: Arc<dyn AnalysisRequestRepository + Send + Sync>,
    pub(crate) conversations: Arc<dyn ConversationRepository + Send + Sync>,
}

impl<C: Clock> App<C> {
    /// App com tudo em memória (testes e desenvolvimento).
    pub fn in_memory(clock: C) -> Self {
        let daily_limits = Arc::new(InMemoryDailyLimitRepository::default());
        Self {
            clock,
            ingestion: Arc::new(InMemoryIngestionStore::default()),
            daily_limits: daily_limits.clone(),
            daily_limit_log: daily_limits,
            avatars: Arc::new(InMemoryAvatarRepository::default()),
            categories: Arc::new(InMemorySpendingCategoryRepository::default()),
            bill_ceilings: Arc::new(InMemoryBillCeilingRepository::default()),
            dispatcher: Dispatcher::new(),
            goals: Arc::new(InMemoryGoalsStore::default()),
            ties: Arc::new(InMemoryTieStore::default()),
            goals_settings: Arc::new(InMemoryGoalsSettings::default()),
            dismissed: Arc::new(InMemoryDismissedSuggestions::default()),
            credentials: Arc::new(InMemoryCredentialRepository::default()),
            keychain: Arc::new(InMemoryKeychain::default()),
            connections: Arc::new(InMemoryConnectionSettings::default()),
            wealth: Arc::new(InMemoryWealthRepository::default()),
            retirement: Arc::new(InMemoryRetirementPlanRepository::default()),
            analysis: Arc::new(InMemoryAnalysisRequestRepository::default()),
            conversations: Arc::new(InMemoryConversationRepository::default()),
        }
    }

    /// App sobre um armazenamento que guarda tudo (o banco local) e o cofre
    /// do sistema, onde ficam os segredos das credenciais.
    pub fn with_storage<S>(
        storage: Arc<S>,
        keychain: Arc<dyn Keychain + Send + Sync>,
        clock: C,
    ) -> Self
    where
        S: IngestionStorage
            + DailyLimitRepository
            + DailyLimitEventLog
            + AvatarRepository
            + SpendingCategoryRepository
            + BillCeilingRepository
            + CredentialRepository
            + ConnectionSettings
            + DeliveryStore
            + GoalsStorage
            + TieStore
            + GoalsSettings
            + DismissedSuggestions
            + WealthRepository
            + RetirementPlanRepository
            + AnalysisRequestRepository
            + ConversationRepository
            + 'static,
    {
        Self {
            clock,
            ingestion: storage.clone(),
            daily_limits: storage.clone(),
            daily_limit_log: storage.clone(),
            avatars: storage.clone(),
            categories: storage.clone(),
            bill_ceilings: storage.clone(),
            credentials: storage.clone(),
            connections: storage.clone(),
            goals: storage.clone(),
            ties: storage.clone(),
            goals_settings: storage.clone(),
            dismissed: storage.clone(),
            wealth: storage.clone(),
            retirement: storage.clone(),
            analysis: storage.clone(),
            conversations: storage.clone(),
            dispatcher: Dispatcher::with_store(Box::new(storage)),
            keychain,
        }
    }

    pub fn clock(&self) -> &C {
        &self.clock
    }

    /// SyncOpenFinance e, em seguida, a entrega dos eventos ao Daily Limit.
    pub fn sync_open_finance<S: OpenFinanceSource + ?Sized>(
        &self,
        source: &S,
    ) -> Result<SyncSummary, AppError> {
        let report = ingestion::sync_open_finance(source, &*self.ingestion, self.clock.now())?;
        if let Some(at) = report.source_updated_at {
            // Uma falha aqui não desfaz a sincronização, que já terminou (EX3).
            let _ = self.connections.set_bank_updated_at(at);
        }
        // Entrega o que chegou mesmo se as faturas falharem: a próxima
        // sincronização as publica (BC8).
        let bills = self.update_card_bills();
        self.dispatch();
        bills?;
        Ok(SyncSummary {
            imported: report.imported,
            duplicates: report.duplicates,
            reclassified: report.reclassified,
            rejected: report.rejected,
        })
    }

    /// Entrega os eventos pendentes. Uma falha técnica fica para a próxima.
    pub fn dispatch(&self) -> DispatchReport {
        let targets = Targets {
            daily_limits: &*self.daily_limits,
            daily_limit_log: &*self.daily_limit_log,
            categories: &*self.categories,
            goals: &*self.goals,
            ties: &*self.ties,
            settings: &*self.goals_settings,
            transactions: &*self.ingestion,
            avatars: &*self.avatars,
            positions: &*self.ingestion,
            wealth: &*self.wealth,
        };
        self.dispatcher.dispatch(
            &*self.ingestion,
            &targets,
            self.clock.today(),
            self.clock.now(),
        )
    }

    pub fn refusals(&self) -> Vec<Refusal> {
        self.dispatcher.refusals()
    }

    /// Quanto posso gastar hoje? Entrega antes o que estiver pendente.
    pub fn today_limit(&self) -> Result<TodayLimitView, AppError> {
        self.dispatch();
        let dl = current_daily_limit(&*self.daily_limits, self.clock.today(), self.clock.now())
            .map_err(|_| AppError::StorageUnavailable)?;
        Ok(TodayLimitView::of(&dl.today_limit()))
    }
}
