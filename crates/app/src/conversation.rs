//! A conversa com o Claude (CC1–CC4). O app monta o resumo, manda uma
//! pergunta por vez e guarda só o que foi respondido. Quem fala com o Claude
//! é o `adapters`, pela porta [`Assistant`].

use std::sync::atomic::AtomicBool;

use ai_advisor::{
    CategoryFigures, Conversation, ConversationError, ConversationId, FinancialSummary,
    LimitFigures, PreparedQuestion, RepositoryError, SummaryNames,
};
use daily_limit::YearMonth;
use rust_decimal::Decimal;
use serde::Serialize;
use time::Date;

use crate::analysis::local_minute;
use crate::app::{App, AppError, unavailable};
use crate::clock::Clock;
use crate::months::{current_daily_limit, recent_months};
use crate::reactions::MAX_ATTEMPTS;

/// Por que o Claude não respondeu. Sem o texto do erro, que pode ter dados
/// da conta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AssistantError {
    NotInstalled,
    NotLoggedIn,
    /// A cota do plano acabou.
    LimitReached,
    /// O usuário parou a resposta.
    Stopped,
    TimedOut,
    /// O Claude Code tem ferramentas ou uma conta que o app não aceita (CC4).
    Unsafe,
    Failed,
}

/// Quem responde às perguntas.
pub trait Assistant {
    /// Se está instalado e logado. Não envia nada do usuário.
    fn check(&self) -> Result<(), AssistantError>;
    /// Bloqueia até a resposta acabar. `on_text` recebe o texto inteiro
    /// escrito até ali, a cada trecho novo.
    fn ask(
        &self,
        question: &PreparedQuestion,
        on_text: &mut dyn FnMut(&str),
        stop: &AtomicBool,
    ) -> Result<String, AssistantError>;
}

/// Uma pergunta respondida, já com os nomes. Sem `Debug` (C3).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct ConversationTurnView {
    pub question: String,
    pub answer: String,
}

/// Uma conversa como a tela a mostra. Sem `Debug` (C3).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct ConversationView {
    pub id: String,
    /// Data e hora locais (AAAA-MM-DD HH:MM). Os dados são desse momento.
    pub started_at: String,
    pub turns: Vec<ConversationTurnView>,
    pub is_full: bool,
}

impl ConversationView {
    fn of(c: &Conversation, clock: &impl Clock) -> Self {
        Self {
            id: c.id().as_str().to_owned(),
            started_at: local_minute(c.started_at(), clock),
            turns: c
                .turns()
                .iter()
                .map(|t| ConversationTurnView {
                    question: c.with_names(t.question()),
                    answer: c.with_names(t.answer()),
                })
                .collect(),
            is_full: c.is_full(),
        }
    }
}

fn refused(e: ConversationError) -> AppError {
    match e {
        ConversationError::InvalidQuestion => AppError::InvalidQuestion,
        ConversationError::IdentifierInQuestion => AppError::IdentifierInQuestion,
        ConversationError::Full => AppError::ConversationFull,
        ConversationError::InvalidAnswer => AppError::Assistant(AssistantError::Failed),
        ConversationError::InvalidSummary | ConversationError::InvalidSnapshot => {
            AppError::StorageUnavailable
        }
    }
}

fn first_day(month: YearMonth) -> Result<Date, AppError> {
    Date::from_calendar_date(month.year(), month.month(), 1).map_err(unavailable)
}

impl<C: Clock> App<C> {
    /// O texto exato que a pergunta vai enviar, instruções incluídas (CC3).
    /// Não envia nem grava nada.
    pub fn preview_question(&self, id: &str, question: &str) -> Result<String, AppError> {
        let prepared = self.conversation(id)?.prepare(question).map_err(refused)?;
        Ok(format!(
            "{}\n\n{}",
            prepared.instructions(),
            prepared.text()
        ))
    }

    /// Envia a pergunta e, se ela for respondida, guarda as duas (CC2). Um id
    /// novo começa uma conversa. `on_text` recebe a resposta até ali, já com
    /// os nomes.
    pub fn ask_assistant(
        &self,
        id: &str,
        question: &str,
        assistant: &dyn Assistant,
        on_text: &mut dyn FnMut(&str),
        stop: &AtomicBool,
    ) -> Result<ConversationView, AppError> {
        let mut conversation = self.conversation(id)?;
        let prepared = conversation.prepare(question).map_err(refused)?;
        let answer = assistant
            .ask(
                &prepared,
                &mut |text| on_text(&conversation.with_names_so_far(text)),
                stop,
            )
            .map_err(AppError::Assistant)?;
        // A resposta demora: se outra foi guardada enquanto isso, relê.
        for _ in 0..MAX_ATTEMPTS {
            conversation
                .record(&prepared, &answer, self.clock.now())
                .map_err(refused)?;
            let saved = if conversation.version() == 0 {
                self.conversations.add(&mut conversation)
            } else {
                self.conversations.save(&mut conversation)
            };
            match saved {
                Ok(()) => return Ok(ConversationView::of(&conversation, &self.clock)),
                Err(RepositoryError::Conflict | RepositoryError::AlreadyExists) => {
                    conversation = self
                        .conversations
                        .by_id(conversation.id())
                        .map_err(unavailable)?
                        .ok_or(AppError::StorageUnavailable)?;
                }
                Err(e) => return Err(unavailable(e)),
            }
        }
        Err(AppError::StorageUnavailable)
    }

    /// As conversas guardadas, da mais recente para a mais antiga. Só lê.
    pub fn conversations(&self) -> Result<Vec<ConversationView>, AppError> {
        Ok(self
            .conversations
            .recent()
            .map_err(unavailable)?
            .iter()
            .map(|c| ConversationView::of(c, &self.clock))
            .collect())
    }

    /// A conversa guardada, ou uma nova com o resumo de agora.
    fn conversation(&self, id: &str) -> Result<Conversation, AppError> {
        let id = ConversationId::new(id).map_err(unavailable)?;
        if let Some(stored) = self.conversations.by_id(&id).map_err(unavailable)? {
            return Ok(stored);
        }
        let (summary, names) = self.financial_summary()?;
        Conversation::start(id, &summary, &names, self.clock.now()).map_err(refused)
    }

    /// Lê Daily Limit, Goals e Wealth de agora, como conformista (CC3).
    fn financial_summary(&self) -> Result<(FinancialSummary, SummaryNames), AppError> {
        // Entrega antes o que estiver pendente.
        let mut all = self.all_categories()?;
        all.sort_by_key(daily_limit::SpendingCategory::normalized_name);
        let today = self.clock.today();
        let current = YearMonth::of(today);
        let months = recent_months(current);
        let mut categories = Vec::new();
        for c in &all {
            let totals: Vec<Decimal> = months.iter().map(|m| c.month_total(*m).amount()).collect();
            if totals.iter().all(Decimal::is_zero) {
                continue;
            }
            categories.push(CategoryFigures {
                name: c.name().to_owned(),
                totals,
                average: c.historical_average(current).map(|a| a.amount()),
                above_average: c.deviates_in(current).map_err(unavailable)?,
            });
        }
        let daily = current_daily_limit(&*self.daily_limits, today, self.clock.now())
            .map_err(unavailable)?;
        let day = daily.today_limit();
        let (savings_boxes, box_names) = self.box_figures()?;
        let (fixed_bills, bill_names) = self.bill_figures()?;
        let (wealth_total, positions) = self.wealth_figures()?;
        Ok((
            FinancialSummary {
                today,
                limit: LimitFigures {
                    limit: day.limit().amount(),
                    spent: day.spent().amount(),
                    remaining_days: daily.remaining_days(),
                },
                months: months
                    .into_iter()
                    .map(first_day)
                    .collect::<Result<_, _>>()?,
                categories,
                savings_boxes,
                fixed_bills,
                wealth_total,
                positions,
                retirement: self.retirement_figures()?,
            },
            SummaryNames {
                savings_boxes: box_names,
                fixed_bills: bill_names,
            },
        ))
    }
}
