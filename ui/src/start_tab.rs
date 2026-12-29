//! A tela Início (UI12, UI17, AV14–AV17, VS5, VS7): o avatar, o gasto de
//! hoje, as escolhas à espera e o que ainda vem no mês.

use app::{AppError, Clock, ExpectedIncomeView, FixedBillView, LimitBreakdownView, SavingsBoxView};
use dioxus::prelude::*;

use crate::avatar::{accessible_label, drawing, reason, shows_avatar, state_label};
use crate::bank_tabs::{MovementItem, assignable};
use crate::bill_ceiling::CeilingSummary;
use crate::chart::{fall_bars, number};
use crate::entries::{breakdown_lines, horizon_notes};
use crate::goals_tabs::TieItem;
use crate::home::{LimitSignal, Services, SyncView, Tab, TabSignal, sync_once};
use crate::sync::{Trigger, error_message};
use crate::today::{TodayState, long_date, today_state, usage};
use crate::upcoming::upcoming;
use crate::widgets::{Glyph, Icon, Meter, reveal};

#[component]
pub(crate) fn Start(
    services: Services,
    view: Signal<SyncView>,
    limit: LimitSignal,
    tab: TabSignal,
) -> Element {
    let mut explaining = use_signal(|| false);
    let today = long_date(services.app.clock().today());
    let synced = view.read().synced;
    let state = match &*limit.read() {
        Some(Ok((day, _))) => Some(Ok((today_state(day, synced), usage(day)))),
        Some(Err(e)) => Some(Err(*e)),
        None => None,
    };
    let show_avatar = matches!(&state, Some(Ok((s, _))) if shows_avatar(s));
    let value = match state {
        None => rsx! { p { class: "mut", "Calculando…" } },
        Some(Err(e)) => rsx! { p { class: "bad-t", {error_message(e)} } },
        Some(Ok((TodayState::Unreadable, _))) => rsx! {
            p { class: "bad-t", {error_message(AppError::StorageUnavailable)} }
        },
        Some(Ok((TodayState::NoData, _))) => rsx! {
            p { class: "mut", "Ainda não há dados. Configure o acesso ao Meu Pluggy e clique em Atualizar." }
            div { class: "acts",
                button { class: "pri", onclick: move |_| tab.set(Tab::Settings), "Abrir configurações" }
            }
        },
        Some(Ok((
            TodayState::Normal {
                available,
                limit,
                spent,
            },
            bar,
        ))) => rsx! {
            TodayBar { percent: bar.percent, over: bar.over, limit, spent, available }
        },
        Some(Ok((
            TodayState::NothingLeft {
                limit,
                spent,
                deficit,
                over,
            },
            bar,
        ))) => rsx! {
            TodayBar { percent: bar.percent, over: bar.over, limit, spent, available: "R$ 0,00" }
            if let Some(deficit) = deficit {
                p { class: "bad-t", "As contas e os aportes passam do seu saldo em {deficit}. Não sobra limite para hoje." }
            }
            if let Some(over) = over {
                p { class: "bad-t", "Você passou {over} do limite de hoje. O excesso é diluído nos próximos dias." }
            }
        },
    };
    let breakdown = match &*limit.read() {
        Some(Ok((_, breakdown))) if show_avatar => Some(breakdown.clone()),
        _ => None,
    };
    rsx! {
        div { class: "grid eq start",
            section { class: "c12 hero",
                div { class: "top-row",
                    p { class: "mut", {today} }
                    SyncStatus { services: services.clone(), view, limit }
                }
                if show_avatar {
                    AvatarBadge { services: services.clone(), limit }
                }
                div { class: "valor",
                    {value}
                    if breakdown.is_some() {
                        button {
                            class: "quiet",
                            aria_expanded: explaining(),
                            onclick: move |_| explaining.toggle(),
                            "Como esse valor é calculado"
                        }
                    }
                }
            }
            if let Some(breakdown) = breakdown.filter(|_| explaining()) {
                BreakdownCard { breakdown }
            }
            CeilingSummary { services: services.clone(), limit, tab }
            ChoicesCard { services: services.clone(), limit }
            UpcomingCard { services, limit }
        }
    }
}

/// O gasto de hoje dentro do limite (VS7).
#[component]
fn TodayBar(
    percent: rust_decimal::Decimal,
    over: bool,
    limit: String,
    spent: String,
    available: String,
) -> Element {
    rsx! {
        div { class: "uso", title: "Limite de hoje: {limit}",
            Meter { percent, bad: over }
            div { class: "top-row",
                span { "Já gasto " b { {spent} } }
                span { "Pode gastar hoje " b { {available} } }
            }
        }
    }
}

#[component]
fn SyncStatus(services: Services, view: Signal<SyncView>, limit: LimitSignal) -> Element {
    let state = view.read().clone();
    // O aviso, quando há, diz mais que a última atualização.
    let text = state.message.map(str::to_owned).or(state.last);
    rsx! {
        div { class: "sync",
            if let Some(text) = text {
                small { role: "status", {text} }
            }
            button {
                disabled: state.running,
                onclick: move |_| {
                    spawn(sync_once(services.clone(), Trigger::Manual, view, limit));
                },
                Glyph { icon: Icon::Sync }
                if state.running { "Atualizando…" } else { "Atualizar" }
            }
        }
    }
}

/// O avatar e o motivo (AV7, AV14–AV17). Relido sempre que o valor do dia é
/// recalculado, numa thread de trabalho: `avatar` entrega antes os eventos
/// pendentes e grava no banco. Enquanto carrega ou com erro, não aparece.
#[component]
fn AvatarBadge(services: Services, limit: LimitSignal) -> Element {
    let avatar = use_resource(move || {
        // Ler o sinal inscreve o recurso: ele roda de novo quando o limite muda.
        let _ = limit.read();
        let app = services.app.clone();
        async move {
            tokio::task::spawn_blocking(move || app.avatar())
                .await
                .ok()
                .and_then(Result::ok)
        }
    });
    let Some(Some(view)) = avatar.read().clone() else {
        return rsx! {};
    };
    let d = drawing(view.state);
    let label = accessible_label(&view);
    rsx! {
        div { class: "ava {d.class}",
            svg {
                role: "img",
                "aria-label": "{label}",
                view_box: "0 0 100 100",
                path { class: "body", d: d.body }
                circle { class: "eye", cx: "38", cy: d.eyes_y, r: "4.5" }
                circle { class: "eye", cx: "62", cy: d.eyes_y, r: "4.5" }
                path { class: "mouth", d: d.mouth }
            }
            div {
                p { class: "num s", {state_label(view.state)} }
                p { class: "mut", {reason(&view)} }
            }
        }
    }
}

/// A conta do limite, linha a linha, com uma barra para cada parte (UI17).
#[component]
fn BreakdownCard(breakdown: LimitBreakdownView) -> Element {
    let lines = breakdown_lines(&breakdown);
    let bars = fall_bars(&breakdown);
    let last = lines.len().saturating_sub(1);
    let per_day = last.saturating_sub(1);
    let notes = horizon_notes(&breakdown);
    let days = breakdown.remaining_days.max(1);
    let in_red = number(&breakdown.today_limit) < rust_decimal::Decimal::ZERO;
    let note = lines.first().and_then(|l| l.note.clone());
    rsx! {
        section { class: "card c12", onmounted: reveal,
            h2 { "Como esse valor é calculado" }
            if let Some(note) = note {
                small { "Saldo no começo do dia: {note}" }
            }
            for note in notes {
                p { class: "mut", {note} }
            }
            div { class: "fall",
                for (i, (line, bar)) in lines.into_iter().zip(bars).enumerate() {
                    div { key: "{line.label}",
                        span { {line.label} }
                        span { class: "track", "aria-hidden": "true",
                            i {
                                class: match i {
                                    0 | 1 => "",
                                    _ if i < per_day => "out",
                                    _ if i == per_day => "days",
                                    _ if i == last && in_red => "result bad",
                                    _ if i == last => "result",
                                    _ => "",
                                },
                                style: "left: {bar.left}%; width: {bar.width}%; --days: {days}",
                            }
                        }
                        span { class: "v", {line.value} }
                    }
                }
            }
        }
    }
}

/// Os empates (UI22) e os movimentos do banco sem caixinha (CX11), à espera
/// da escolha. Relidos sempre que o valor do dia é recalculado, como depois
/// de uma sincronização.
#[component]
fn ChoicesCard(services: Services, limit: LimitSignal) -> Element {
    let message = use_signal(|| None::<&'static str>);
    let data = {
        let app = services.app.clone();
        use_memo(move || {
            // Ler o sinal inscreve o memo: ele roda de novo quando o limite muda.
            let _ = limit.read();
            Ok((
                app.goal_ties()?,
                app.savings_groups()?,
                app.savings_boxes()?,
            ))
        })
    };
    let (ties, groups, boxes) = match &*data.read() {
        Ok(d) => {
            let d: &(Vec<_>, Vec<_>, Vec<SavingsBoxView>) = d;
            d.clone()
        }
        Err(e) => {
            let e: AppError = *e;
            return rsx! { section { class: "card c6", p { class: "bad-t", {error_message(e)} } } };
        }
    };
    let waiting = !ties.is_empty() || groups.iter().any(|g| !g.pending.is_empty());
    if !waiting && message.read().is_none() {
        return rsx! {};
    }
    rsx! {
        section { class: "card c6 fit",
            h2 { "Para você escolher" }
            if let Some(text) = *message.read() {
                p { class: "message", role: "status", {text} }
            }
            ul { class: "rows",
                for g in groups {
                    for m in g.pending.clone() {
                        MovementItem {
                            key: "{g.id}-{m.number}",
                            services: services.clone(),
                            limit,
                            message,
                            group_id: g.id.clone(),
                            movement: m,
                            choices: assignable(&boxes, &g.id),
                        }
                    }
                }
                for tie in ties {
                    TieItem { key: "{tie.transaction_id}", services: services.clone(), limit, message, tie }
                }
            }
        }
    }
}

type MonthData = (
    Vec<FixedBillView>,
    Vec<ExpectedIncomeView>,
    Vec<SavingsBoxView>,
    u8,
);

/// O que ainda mexe no limite até o fim do mês (VS5).
#[component]
fn UpcomingCard(services: Services, limit: LimitSignal) -> Element {
    let clock_today = services.app.clock().today();
    let last_day = clock_today.month().length(clock_today.year());
    let data = use_resource(move || {
        // Ler o sinal inscreve o recurso: ele roda de novo quando o limite muda.
        let _ = limit.read();
        let app = services.app.clone();
        async move {
            tokio::task::spawn_blocking(move || -> Result<MonthData, AppError> {
                Ok((
                    app.fixed_bills()?,
                    app.expected_incomes()?,
                    app.savings_boxes()?,
                    app.default_contribution_day()?,
                ))
            })
            .await
            .unwrap_or(Err(AppError::StorageUnavailable))
        }
    });
    let lines = match &*data.read() {
        None => return rsx! {},
        Some(Err(e)) => {
            return rsx! { section { class: "card c6", p { class: "bad-t", {error_message(*e)} } } };
        }
        Some(Ok((bills, incomes, boxes, day))) => upcoming(bills, incomes, boxes, *day, last_day),
    };
    if lines.is_empty() {
        return rsx! {};
    }
    rsx! {
        section { class: "card c6",
            h2 { "Até o fim do mês" }
            ul { class: "rows",
                for (i, l) in lines.into_iter().enumerate() {
                    li { key: "{i}",
                        span { class: "day", {l.day.to_string()} }
                        span { class: "m",
                            {l.name}
                            p { class: if l.late { "bad-t" } else { "" }, {l.detail} }
                        }
                        span { class: "v", {l.amount} }
                    }
                }
            }
        }
    }
}
