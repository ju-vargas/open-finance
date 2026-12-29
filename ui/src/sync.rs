//! A sincronização vista da interface: uma de cada vez, e uma mensagem por
//! erro (UI9, UI10).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use app::{
    App, AppError, AssistantError, Clock, CredentialProvider, OpenFinanceConnector, SyncSummary,
};

/// Deixa só uma sincronização rodar por vez.
#[derive(Default)]
pub struct SyncGate {
    running: AtomicBool,
}

/// Enquanto existe, o portão está fechado; ao sair, mesmo depois de um
/// erro, ele se abre.
pub struct SyncTicket {
    gate: Arc<SyncGate>,
}

impl SyncGate {
    /// `None` se outra sincronização já está rodando.
    pub fn try_start(self: &Arc<Self>) -> Option<SyncTicket> {
        self.running
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| SyncTicket { gate: self.clone() })
    }
}

impl Drop for SyncTicket {
    fn drop(&mut self) {
        self.gate.running.store(false, Ordering::Release);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// Ao abrir o app e a cada 6 horas.
    Automatic,
    /// O botão "Atualizar".
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncOutcome {
    Done(SyncSummary),
    /// Outra sincronização está rodando.
    Busy,
    /// Automática sem a credencial do Meu Pluggy: nem tentou.
    NotConfigured,
    Failed(AppError),
}

/// Bloqueia até a fonte responder: a interface chama numa thread de
/// trabalho, nunca na linha da tela (PL5).
pub fn run_sync<C: Clock>(
    app: &App<C>,
    gate: &Arc<SyncGate>,
    connector: &dyn OpenFinanceConnector,
    trigger: Trigger,
) -> SyncOutcome {
    let Some(_ticket) = gate.try_start() else {
        return SyncOutcome::Busy;
    };
    if trigger == Trigger::Automatic {
        match app.credential_status(CredentialProvider::OpenFinance) {
            Ok(status) if !status.configured => return SyncOutcome::NotConfigured,
            Ok(_) => {}
            Err(e) => return SyncOutcome::Failed(e),
        }
    }
    match app.sync_open_finance_now(connector) {
        Ok(summary) => SyncOutcome::Done(summary),
        Err(e) => SyncOutcome::Failed(e),
    }
}

pub fn error_message(error: AppError) -> &'static str {
    match error {
        AppError::ConnectionExpired => {
            "A conexão com o banco venceu ou espera uma ação sua. Renove a conexão no Meu Pluggy."
        }
        AppError::SourceUnauthorized => {
            "O Meu Pluggy recusou a credencial. Reconfigure o Client ID e o Client Secret; o Client Secret vence em 180 dias."
        }
        AppError::NoConnections => "Informe as conexões do Meu Pluggy antes de atualizar.",
        AppError::CredentialMissing => {
            "A credencial não está no cofre do sistema. Configure-a de novo."
        }
        AppError::SourceUnavailable => {
            "O Meu Pluggy não respondeu. O app tenta de novo mais tarde."
        }
        AppError::SourceInvalidResponse => {
            "O Meu Pluggy respondeu fora do formato esperado. O app tenta de novo mais tarde."
        }
        AppError::StorageUnavailable => "Não foi possível gravar no banco de dados.",
        AppError::InvalidCredential => {
            "Credencial inválida: não pode ficar vazia nem ter espaços ou caracteres de controle."
        }
        AppError::InvalidConnection => {
            "Algum id não é um id de conexão válido (formato UUID), ou há mais de 20 conexões. Nada foi alterado."
        }
        AppError::KeychainUnavailable => {
            "O cofre de senhas do sistema não respondeu. Destrave o cofre e tente de novo."
        }
        AppError::InvalidExpense => {
            "Gasto inválido: o valor precisa ser maior que zero, a data não pode ser futura, e a descrição e a categoria não podem ficar vazias."
        }
        AppError::UnknownExpense => {
            "Esse gasto não existe mais ou deixou de contar como gasto. A lista foi atualizada."
        }
        AppError::InvalidCategory => "Escreva o nome da categoria, com até 40 letras.",
        AppError::InvalidNote => "Escreva a nota numa linha só, com até 100 letras.",
        AppError::InvalidCategoryRule => {
            "Escreva o nome da loja como aparece no extrato. Pix e transferências não têm regra."
        }
        AppError::InvalidBillingCycle => {
            "Informe dois dias diferentes, de 1 a 31, para o fechamento e o vencimento."
        }
        AppError::InvalidPurchase => "Informe um valor, como 1500,00, e de 1 a 48 parcelas.",
        AppError::InvalidBillCeiling => "Informe um valor de zero para cima, como 1500,00.",
        AppError::CeilingAboveAutomatic => {
            "O teto não pode passar do automático. Informe um valor menor."
        }
        AppError::UnknownCard => "Este cartão não existe mais.",
        AppError::InvalidIncome => {
            "Receita inválida: o valor precisa ser maior que zero, o dia entre 1 e 31, e a descrição não pode ficar vazia."
        }
        AppError::InvalidWalletAmount => "O valor da carteira não pode ser negativo.",
        AppError::UnknownIncome => "Essa receita não existe mais. A lista foi atualizada.",
        AppError::InvalidSavingsBox => {
            "Caixinha inválida: a meta precisa ser maior que zero, o prazo não pode ser de um mês que já passou, o nome não pode ficar vazio e o dia do aporte fica entre 1 e 31. Uma caixinha encerrada não muda mais."
        }
        AppError::InvalidFixedBill => {
            "Conta fixa inválida: o valor precisa ser maior que zero, o dia entre 1 e 31, e a descrição não pode ficar vazia. Uma conta removida não muda mais."
        }
        AppError::UnknownSavingsBox => "Essa caixinha não existe mais. A lista foi atualizada.",
        AppError::UnknownFixedBill => "Essa conta fixa não existe mais. A lista foi atualizada.",
        AppError::InvalidYield => {
            "Rendimento inválido: não pode ser zero nem deixar o valor guardado negativo."
        }
        AppError::DuplicateId => "Esse cadastro já foi enviado.",
        AppError::UnknownTie => "Essa escolha já foi feita ou descartada. A lista foi atualizada.",
        AppError::TieChoiceRefused => {
            "Essa opção não serve mais para esta transação. Escolha outra ou descarte."
        }
        AppError::InvalidContributionDay => "O dia do aporte precisa ficar entre 1 e 31.",
        AppError::InvalidSuggestion => "Essa sugestão não é válida. A lista foi atualizada.",
        AppError::InvalidSavingsGroup => {
            "Divisão inválida: os valores das caixinhas não podem passar do total do banco, e cada caixinha precisa estar aberta e sem outro grupo."
        }
        AppError::UnknownSavingsGroup => {
            "Esse grupo do banco não existe mais. A lista foi atualizada."
        }
        AppError::ShareMoveRefused => {
            "Não deu para mover: o valor precisa ser maior que zero e caber no que a origem tem, e a caixinha precisa estar aberta e sem outro grupo."
        }
        AppError::GroupMovementRefused => {
            "Esse movimento não pôde ir para a caixinha: ele já foi atribuído, o resgate é maior que a parte dela, ou ela não aceita. Escolha outra."
        }
        AppError::InvalidRetirementQuestionnaire => {
            "Questionário inválido: as idades vão de 0 a 120, e a da aposentadoria precisa ser maior que a atual. A renda precisa ser maior que zero, e o aporte não pode ser negativo, os dois com até 2 casas. A rentabilidade fica acima de −100% e até 100%, e a taxa de retirada acima de 0% e até 100%, as duas com até 4 casas. Valores grandes demais também são recusados."
        }
        AppError::UnknownRetirementPlan => {
            "Ainda não há plano de aposentadoria. Responda o questionário primeiro."
        }
        AppError::NothingToAnalyze => {
            "Não há dados para esse pedido. A análise de planos precisa de uma caixinha ou do plano de aposentadoria; o orçamento precisa de uma caixinha; a pesquisa precisa de uma ação com ticker no patrimônio."
        }
        AppError::InvalidAnalysisAnswer => {
            "Resposta inválida: cole um texto que não esteja vazio, com até 100.000 caracteres."
        }
        AppError::InvalidQuestion => "Escreva uma pergunta com até 2.000 letras.",
        AppError::IdentifierInQuestion => {
            "A pergunta parece ter um CPF, um CNPJ, um cartão, um telefone, um e-mail ou outro número longo. Tire-o antes de enviar."
        }
        AppError::ConversationFull => "Esta conversa chegou a 20 perguntas. Comece uma nova.",
        AppError::Assistant(e) => assistant_message(e),
        AppError::UnknownAnalysisRequest => {
            "Esse pedido não existe mais: o histórico guarda só os últimos 20."
        }
    }
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Só contagens: nenhum valor, descrição ou conta.
pub fn summary_text(summary: &SyncSummary) -> String {
    [
        count(summary.imported, "importada", "importadas"),
        count(summary.duplicates, "já existia", "já existiam"),
        count(summary.reclassified, "reclassificada", "reclassificadas"),
        count(summary.rejected, "recusada", "recusadas"),
    ]
    .join(", ")
}

/// Por que o Claude não respondeu (CC4, CC5).
fn assistant_message(e: AssistantError) -> &'static str {
    match e {
        AssistantError::NotInstalled => {
            "O Claude Code não foi encontrado neste computador. Instale-o, ou use o pedido à mão abaixo."
        }
        AssistantError::NotLoggedIn => {
            "O Claude Code não está logado. Abra um terminal, rode \"claude\" e entre na sua conta."
        }
        AssistantError::LimitReached => {
            "A cota do seu plano do Claude acabou por enquanto. Tente mais tarde."
        }
        AssistantError::Stopped => "Resposta parada. Nada foi guardado.",
        AssistantError::TimedOut => "O Claude demorou mais de 3 minutos e foi encerrado.",
        AssistantError::Unsafe => {
            "O Claude Code abriu com ferramentas ou com uma chave de API que o app não aceita. A resposta foi recusada."
        }
        AssistantError::Failed => {
            "O Claude Code não respondeu como esperado. Confira a internet e se ele está atualizado."
        }
    }
}
