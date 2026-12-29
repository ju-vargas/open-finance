//! As telas da inicialização (UI5, UI6). A lógica fica em `startup` e
//! `recovery`; aqui só o desenho e a troca de telas.

use std::sync::Arc;

use adapters::{DataLocation, OsKeychain, SystemClock, data_location};
use app::App;
use dioxus::prelude::*;
use zeroize::Zeroizing;

use crate::home::{Home, Services};
use crate::recovery::Challenge;
use crate::startup::{
    Outcome, Problem, Ready, RecoverError, SharedKeychain, open, problem_message, recover,
};
use crate::sync::SyncGate;
use crate::zoom::use_zoom;

const STYLE: &str = include_str!("style.css");

const WARNING: &str = "Guarde num gerenciador de senhas ou no papel. Quem tiver este código e o arquivo do banco lê seus dados. Sem ele e sem o cofre do sistema, os dados se perdem.";

/// O que a inicialização precisa guardar para uma recuperação.
struct Session {
    location: DataLocation,
    keychain: SharedKeychain,
}

enum Screen {
    Failed(Problem),
    Recover {
        session: Session,
        invalid: bool,
    },
    Code {
        /// Na caixa: a tela guarda o app inteiro, e as outras variantes são pequenas.
        ready: Box<Ready<SystemClock>>,
        code: Zeroizing<String>,
    },
    Home(Arc<App<SystemClock>>),
    /// Só durante a troca de uma tela para outra.
    Switching,
}

fn start() -> Screen {
    let location = match data_location() {
        Ok(l) => l,
        Err(e) => return Screen::Failed(e.into()),
    };
    let clock = match SystemClock::new() {
        Ok(c) => c,
        Err(e) => return Screen::Failed(e.into()),
    };
    let keychain: SharedKeychain = match OsKeychain::new(location.keychain_service()) {
        Ok(k) => Arc::new(k),
        Err(_) => return Screen::Failed(Problem::KeychainUnavailable),
    };
    match open(location.database(), keychain.clone(), clock) {
        Outcome::Ready(ready) => opened(*ready),
        Outcome::NeedsRecovery => Screen::Recover {
            session: Session { location, keychain },
            invalid: false,
        },
        Outcome::Failed(p) => Screen::Failed(p),
    }
}

/// Banco aberto: mostra o código se ainda não foi confirmado.
fn opened(ready: Ready<SystemClock>) -> Screen {
    match ready.pending_code() {
        Ok(Some(code)) => Screen::Code {
            ready: Box::new(ready),
            code,
        },
        Ok(None) => Screen::Home(Arc::new(ready.into_app())),
        Err(p) => Screen::Failed(p),
    }
}

#[component]
pub fn Root() -> Element {
    use_zoom();
    let screen = use_signal(start);
    let gate = use_signal(|| Arc::new(SyncGate::default()));
    // O app aberto traz a barra do topo; as telas da abertura são um cartão só.
    let opening = |card: Element| {
        rsx! {
            main { class: "opening",
                p { class: "brand", "Finanças" }
                section { class: "card", {card} }
            }
        }
    };
    let body = match &*screen.read() {
        Screen::Failed(p) => opening(rsx! { Failure { problem: *p } }),
        Screen::Recover { invalid, .. } => {
            opening(rsx! { RecoverForm { screen, invalid: *invalid } })
        }
        Screen::Code { .. } => opening(rsx! { CodeScreen { screen } }),
        Screen::Home(app) => rsx! {
            Home {
                services: Services {
                    app: app.clone(),
                    gate: gate.read().clone(),
                },
            }
        },
        Screen::Switching => rsx! {},
    };
    rsx! {
        style { {STYLE} }
        {body}
    }
}

#[component]
fn Failure(problem: Problem) -> Element {
    rsx! {
        h1 { "Não foi possível abrir o app" }
        p { class: "bad-t", {problem_message(problem)} }
    }
}

#[component]
fn RecoverForm(screen: Signal<Screen>, invalid: bool) -> Element {
    let mut screen = screen;
    // Campo sem `value` controlado: o texto só é lido ao enviar, e nenhuma
    // tecla digitada depressa se perde numa nova renderização.
    let submit = move |event: FormEvent| {
        event.prevent_default();
        let code = match event.get_first("code") {
            Some(FormValue::Text(text)) => Zeroizing::new(text),
            _ => Zeroizing::new(String::new()),
        };
        let current = std::mem::replace(&mut *screen.write(), Screen::Switching);
        let next = match current {
            Screen::Recover { session, .. } => match SystemClock::new() {
                Err(e) => Screen::Failed(e.into()),
                Ok(clock) => match recover(
                    session.location.database(),
                    &code,
                    session.keychain.clone(),
                    clock,
                ) {
                    Ok(ready) => opened(ready),
                    Err(RecoverError::InvalidCode) => Screen::Recover {
                        session,
                        invalid: true,
                    },
                    Err(RecoverError::Problem(p)) => Screen::Failed(p),
                },
            },
            other => other,
        };
        screen.set(next);
    };
    rsx! {
        h1 { "Digite o código de recuperação" }
        p { class: "mut", "O banco existe, mas a chave dele não está no cofre do sistema. O código de recuperação abre o banco e devolve a chave ao cofre." }
        form { onsubmit: submit,
            input {
                r#type: "password",
                autocomplete: "off",
                spellcheck: "false",
                name: "code",
                aria_label: "Código de recuperação",
            }
            div {
                button { class: "pri", r#type: "submit", "Abrir" }
            }
        }
        if invalid {
            p { class: "bad-t", role: "alert", "Código inválido. Confira e tente de novo." }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Show,
    Confirm(Challenge),
}

#[component]
fn CodeScreen(screen: Signal<Screen>) -> Element {
    let mut step = use_signal(|| Step::Show);
    let mut answers = use_signal(|| std::array::from_fn::<String, 4, _>(|_| String::new()));
    let mut message = use_signal(|| None::<&'static str>);
    let mut screen = screen;

    let code = match &*screen.read() {
        Screen::Code { code, .. } => Zeroizing::new(code.as_str().to_owned()),
        _ => Zeroizing::new(String::new()),
    };

    let mut confirm_step = move || match Challenge::draw() {
        Ok(challenge) => {
            answers.set(std::array::from_fn(|_| String::new()));
            message.set(None);
            step.set(Step::Confirm(challenge));
        }
        Err(_) => message.set(Some(problem_message(Problem::RandomUnavailable))),
    };

    let copy = {
        let code = code.clone();
        move |_| {
            let code = code.clone();
            spawn(async move {
                let mut eval = document::eval(
                    "const v = await dioxus.recv(); try { await navigator.clipboard.writeText(v); dioxus.send(true); } catch (e) { dioxus.send(false); }",
                );
                let sent = eval.send(code.as_str()).is_ok();
                let copied = sent && matches!(eval.recv::<bool>().await, Ok(true));
                message.set(Some(if copied {
                    "Código copiado."
                } else {
                    "Não foi possível copiar. Selecione o código e copie à mão."
                }));
            });
        }
    };

    let check = move |event: FormEvent| {
        event.prevent_default();
        let Step::Confirm(challenge) = *step.read() else {
            return;
        };
        let right = match &*screen.read() {
            Screen::Code { code, .. } => challenge.check(code, &answers.read()),
            _ => false,
        };
        if !right {
            message.set(Some(
                "Algum caractere não confere. Confira o código guardado.",
            ));
            return;
        }
        let current = std::mem::replace(&mut *screen.write(), Screen::Switching);
        let next = match current {
            Screen::Code { ready, .. } => match ready.acknowledge_code() {
                Ok(()) => Screen::Home(Arc::new(ready.into_app())),
                Err(p) => Screen::Failed(p),
            },
            other => other,
        };
        screen.set(next);
    };

    let body = match *step.read() {
        Step::Show => rsx! {
            h1 { "Seu código de recuperação" }
            p { class: "warning", {WARNING} }
            p { class: "code", {code.as_str()} }
            div { class: "acts",
                button { onclick: copy, "Copiar" }
                button { class: "pri", onclick: move |_| confirm_step(), "Já guardei" }
            }
        },
        Step::Confirm(challenge) => rsx! {
            h1 { "Confirme o código" }
            p { class: "mut", "Para confirmar, digite estes caracteres do código, sem contar os hífens:" }
            form { onsubmit: check,
                div { class: "answers",
                    for (slot, ordinal) in challenge.ordinals().into_iter().enumerate() {
                        label { key: "{ordinal}",
                            "{ordinal}º"
                            input {
                                maxlength: "1",
                                autocomplete: "off",
                                spellcheck: "false",
                                value: "{answers.read().get(slot).cloned().unwrap_or_default()}",
                                oninput: move |e| {
                                    if let Some(answer) = answers.write().get_mut(slot) {
                                        *answer = e.value();
                                    }
                                },
                            }
                        }
                    }
                }
                div { class: "acts",
                    button { class: "pri", r#type: "submit", "Confirmar" }
                    button {
                        r#type: "button",
                        onclick: move |_| {
                            message.set(None);
                            step.set(Step::Show);
                        },
                        "Ver o código de novo"
                    }
                }
            }
        },
    };

    rsx! {
        {body}
        if let Some(text) = *message.read() {
            p { class: "message", role: "status", {text} }
        }
    }
}
