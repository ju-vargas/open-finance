//! O app aberto: a barra do topo, a troca de telas e a sincronização (UI9).
//! A lógica fica em `sync`.

use std::sync::Arc;
use std::time::Duration;

use adapters::{PluggyConnector, SystemClock};
use app::{App, AppError, Clock, LimitBreakdownView, TodayLimitView};
use dioxus::prelude::*;

use crate::boxes_tab::SavingsBoxesTab;
use crate::calendar::CalendarTab;
use crate::cards::CardTab;
use crate::categories::CategoriesTab;
use crate::chat::{AiTab, use_chat};
use crate::goals_tabs::FixedBillsTab;
use crate::money_tabs::{CashTab, IncomeTab};
use crate::settings_tab::SettingsTab;
use crate::start_tab::Start;
use crate::statement::StatementTab;
use crate::sync::{SyncGate, SyncOutcome, Trigger, error_message, run_sync, summary_text};
use crate::today::until_midnight;
use crate::wealth::RetirementTab;
use crate::widgets::{Glyph, Icon, MENU_SCRIPT};

const SIX_HOURS: Duration = Duration::from_secs(21_600);

/// O que as telas do app aberto compartilham.
#[derive(Clone)]
pub struct Services {
    pub app: Arc<App<SystemClock>>,
    pub gate: Arc<SyncGate>,
}

impl PartialEq for Services {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.app, &other.app)
    }
}

#[derive(Clone, Default, PartialEq)]
pub(crate) struct SyncView {
    pub(crate) running: bool,
    /// Houve uma sincronização bem-sucedida desde que o app abriu.
    pub(crate) synced: bool,
    pub(crate) last: Option<String>,
    pub(crate) message: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Tab {
    Start,
    Cash,
    Statement,
    Calendar,
    Income,
    Card,
    FixedBills,
    Categories,
    SavingsBoxes,
    Retirement,
    Analysis,
    Settings,
}

pub(crate) type TabSignal = Signal<Tab>;

impl Tab {
    const GROUPS: [&'static [Tab]; 3] = [
        &[Tab::Start, Tab::Cash, Tab::Statement, Tab::Calendar],
        &[Tab::Income, Tab::Card, Tab::FixedBills, Tab::Categories],
        &[Tab::SavingsBoxes, Tab::Retirement, Tab::Analysis],
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Start => "Início",
            Self::Cash => "Dinheiro",
            Self::Statement => "Extrato",
            Self::Calendar => "Calendário",
            Self::Income => "Receitas",
            Self::Card => "Cartão",
            Self::FixedBills => "Contas fixas",
            Self::Categories => "Categorias",
            Self::SavingsBoxes => "Patrimônio e caixinhas",
            Self::Retirement => "Aposentadoria",
            Self::Analysis => "IA",
            Self::Settings => "Configurações",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Start => Icon::Home,
            Self::Cash => Icon::Cash,
            Self::Statement => Icon::List,
            Self::Calendar => Icon::Calendar,
            Self::Income => Icon::Income,
            Self::Card => Icon::Card,
            Self::FixedBills => Icon::Bill,
            Self::Categories => Icon::Grid,
            Self::SavingsBoxes => Icon::Safe,
            Self::Retirement => Icon::Sun,
            Self::Analysis => Icon::Spark,
            Self::Settings => Icon::Settings,
        }
    }
}

pub(crate) type LimitSignal =
    Signal<Option<Result<(TodayLimitView, LimitBreakdownView), AppError>>>;

/// Recalcula o limite numa thread de trabalho: `today_limit` entrega antes
/// os eventos pendentes e grava no banco (UI13).
pub(crate) async fn refresh_limit(services: Services, mut limit: LimitSignal) {
    let app = services.app.clone();
    let result =
        tokio::task::spawn_blocking(move || Ok((app.today_limit()?, app.limit_breakdown()?)))
            .await
            .unwrap_or(Err(AppError::StorageUnavailable));
    limit.set(Some(result));
}

/// Uma sincronização numa thread de trabalho; a tela só espera o resultado.
pub(crate) async fn sync_once(
    services: Services,
    trigger: Trigger,
    mut view: Signal<SyncView>,
    limit: LimitSignal,
) {
    let was_running = view.read().running;
    view.write().running = true;
    let Services { app, gate } = services.clone();
    let result = tokio::task::spawn_blocking(move || {
        let outcome = run_sync(&app, &gate, &PluggyConnector::new(), trigger);
        let clock = app.clock();
        (outcome, clock.local_at(clock.now()))
    })
    .await;
    let synced = matches!(result, Ok((SyncOutcome::Done(_), _)));
    {
        let mut v = view.write();
        v.running = was_running;
        apply(&mut v, result);
    }
    if synced {
        refresh_limit(services, limit).await;
    }
}

type SyncResult = Result<(SyncOutcome, time::PrimitiveDateTime), tokio::task::JoinError>;

/// `v.running` chega com o valor de antes desta sincronização.
fn apply(v: &mut SyncView, result: SyncResult) {
    let was_running = v.running;
    v.running = false;
    match result {
        Ok((SyncOutcome::Done(summary), at)) => {
            v.synced = true;
            v.last = Some(format!(
                "Atualizado em {:02}/{:02} às {:02}:{:02}: {}.",
                at.day(),
                u8::from(at.month()),
                at.hour(),
                at.minute(),
                summary_text(&summary)
            ));
            v.message = None;
        }
        Ok((SyncOutcome::Busy, _)) => {
            v.running = was_running;
            v.message = Some("Já está atualizando.");
        }
        Ok((SyncOutcome::NotConfigured, _)) => {
            v.message = Some("Configure o acesso ao Meu Pluggy em Configurações para atualizar.");
        }
        Ok((SyncOutcome::Failed(e), _)) => v.message = Some(error_message(e)),
        Err(_) => v.message = Some("A atualização parou com um erro inesperado."),
    }
}

#[component]
pub fn Home(services: Services) -> Element {
    let mut tab: TabSignal = use_signal(|| Tab::Start);
    let view = use_signal(SyncView::default);
    let limit: LimitSignal = use_signal(|| None);
    let chat = use_chat();
    // Ao abrir e a cada 6 horas (UI9).
    {
        let services = services.clone();
        use_future(move || {
            let services = services.clone();
            async move {
                loop {
                    sync_once(services.clone(), Trigger::Automatic, view, limit).await;
                    tokio::time::sleep(SIX_HOURS).await;
                }
            }
        });
    }
    // Ao abrir e a cada virada do dia em São Paulo (UI13).
    {
        let services = services.clone();
        use_future(move || {
            let services = services.clone();
            async move {
                loop {
                    refresh_limit(services.clone(), limit).await;
                    let clock = services.app.clock();
                    tokio::time::sleep(until_midnight(clock.local_at(clock.now()))).await;
                }
            }
        });
    }
    use_effect(|| {
        document::eval(MENU_SCRIPT);
    });
    let current = *tab.read();
    rsx! {
        header { class: "top",
            button { class: "brand", onclick: move |_| tab.set(Tab::Start), "Finanças" }
            nav { aria_label: "Telas",
                for (i, group) in Tab::GROUPS.into_iter().enumerate() {
                    div { key: "{i}",
                        for t in group.iter().copied() {
                            TabButton { key: "{t.name()}", tab, target: t }
                        }
                    }
                }
            }
            TabButton { tab, target: Tab::Settings }
        }
        main {
            match current {
                Tab::Start => rsx! { Start { services, view, limit, tab } },
                Tab::Cash => rsx! { CashTab { services, limit } },
                Tab::Statement => rsx! { StatementTab { services, limit } },
                Tab::Calendar => rsx! { CalendarTab { services, limit } },
                Tab::Income => rsx! { IncomeTab { services, limit } },
                Tab::Card => rsx! { CardTab { services, limit, tab } },
                Tab::SavingsBoxes => rsx! { SavingsBoxesTab { services, limit, tab } },
                Tab::FixedBills => rsx! { FixedBillsTab { services, limit } },
                Tab::Categories => rsx! { CategoriesTab { services, limit } },
                Tab::Retirement => rsx! { RetirementTab { services } },
                Tab::Analysis => rsx! { AiTab { services, chat } },
                Tab::Settings => rsx! { SettingsTab { services } },
            }
        }
    }
}

#[component]
fn TabButton(tab: TabSignal, target: Tab) -> Element {
    let mut tab = tab;
    let on = *tab.read() == target;
    rsx! {
        button {
            class: if on { "t on" } else { "t" },
            title: target.name(),
            aria_label: target.name(),
            aria_current: if on { "page" },
            onclick: move |_| tab.set(target),
            Glyph { icon: target.icon() }
            span { {target.name()} }
        }
    }
}
