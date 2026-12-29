//! As peças que as telas repetem: ícones, valores grandes, a barra de
//! progresso e o menu "Mais ações" (VS10).

use dioxus::html::ScrollBehavior;
use dioxus::prelude::*;
use rust_decimal::Decimal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Home,
    Cash,
    List,
    Calendar,
    Income,
    Card,
    Bill,
    Grid,
    Safe,
    Sun,
    Spark,
    Settings,
    Sync,
    Cart,
    Fork,
    Car,
    Ticket,
    Heart,
    Shirt,
    Dots,
}

impl Icon {
    /// O traço, num quadro de 24 × 24.
    fn path(self) -> &'static str {
        match self {
            Self::Home => "M4 11l8-7 8 7v9h-5v-6H9v6H4z",
            Self::Cash => "M3 7h18v11H3zM12 10a2.5 2.5 0 100 5 2.5 2.5 0 000-5M6 10v0M18 15v0",
            Self::List => "M9 6h11M9 12h11M9 18h11M4 6v0M4 12v0M4 18v0",
            Self::Calendar => "M4 6h16v14H4zM4 10h16M8 3v4M16 3v4",
            Self::Income => "M12 4v11M7 11l5 5 5-5M4 20h16",
            Self::Card => "M3 6h18v12H3zM3 10h18M6 15h4",
            Self::Bill => "M6 3h12v18l-3-2-3 2-3-2-3 2zM9 8h6M9 12h6",
            Self::Grid => "M4 4h9v16H4zM16 4h4v7h-4zM16 14h4v6h-4z",
            Self::Safe => "M4 5h16v13H4zM12 9a2.5 2.5 0 100 5 2.5 2.5 0 000-5M7 18v2M17 18v2",
            Self::Sun => "M4 18h16M7 18a5 5 0 0110 0M12 5v4M4.5 9.5l2 2M19.5 9.5l-2 2",
            Self::Spark => {
                "M12 4l1.8 5.2L19 11l-5.2 1.8L12 18l-1.8-5.2L5 11l5.2-1.8zM19 17v4M17 19h4"
            }
            Self::Settings => {
                "M4 7h9M17 7h3M4 17h3M11 17h9M15 5a2 2 0 100 4 2 2 0 000-4M9 15a2 2 0 100 4 2 2 0 000-4"
            }
            Self::Sync => "M20 11a8 8 0 00-14-4L4 9M4 4v5h5M4 13a8 8 0 0014 4l2-2M20 20v-5h-5",
            Self::Cart => "M3 4h2l2.5 11h10L20 7H6M9 19v0M16 19v0",
            Self::Fork => "M7 3v18M4 3v5a3 3 0 006 0V3M17 21v-7M17 14c-3 0-3-11 0-11z",
            Self::Car => "M4 16v-4l2-6h12l2 6v4zM4 12h16M7 16v3M17 16v3",
            Self::Ticket => "M3 7h18v3a2 2 0 000 4v3H3v-3a2 2 0 000-4zM14 7v10",
            Self::Heart => "M12 20C5 15 3 11 4 8c1-4 6-4 8 0 2-4 7-4 8 0 1 3-1 7-8 12z",
            Self::Shirt => "M8 4l-5 4 2 4 2-1v9h10v-9l2 1 2-4-5-4a4 4 0 01-8 0z",
            Self::Dots => "M6 12v0M12 12v0M18 12v0",
        }
    }
}

#[component]
pub(crate) fn Glyph(icon: Icon) -> Element {
    rsx! {
        svg {
            class: if icon == Icon::Dots { "i dots" } else { "i" },
            view_box: "0 0 24 24",
            "aria-hidden": "true",
            path { d: icon.path() }
        }
    }
}

/// "R$ 1.234,50" em "R$ 1.234" e ",50". Sem vírgula, a segunda parte é vazia.
pub fn split_cents(text: &str) -> (&str, &str) {
    text.rfind(',')
        .and_then(|at| text.split_at_checked(at))
        .unwrap_or((text, ""))
}

/// Um valor em destaque, com os centavos mais claros.
#[component]
pub(crate) fn Amount(text: String) -> Element {
    let (units, cents) = split_cents(&text);
    rsx! {
        {units}
        span { class: "cents", {cents} }
    }
}

/// Uma barra de 0 a 100. O que ela diz está sempre em texto ao lado.
#[component]
pub(crate) fn Meter(percent: Decimal, #[props(default)] bad: bool) -> Element {
    rsx! {
        div { class: "meter", "aria-hidden": "true",
            i { class: if bad { "bad" } else { "" }, style: "width: {percent}%" }
        }
    }
}

/// Fecha o menu num clique fora, depois de uma ação ou com Escape. Um botão
/// com `data-keep` pede confirmação: o menu continua aberto. Texto fixo, sem
/// nenhum dado do app.
pub(crate) const MENU_SCRIPT: &str = r#"
if (!window.financasMenus) {
  window.financasMenus = true;
  const open = () => document.querySelectorAll(".menu[open]");
  addEventListener("click", (e) => {
    const action = e.target.closest(".menu button");
    const keep = action && action.hasAttribute("data-keep");
    open().forEach((m) => {
      if (!m.contains(e.target) || (action && !keep)) { m.open = false; }
    });
  });
  addEventListener("keydown", (e) => {
    if (e.key !== "Escape") { return; }
    open().forEach((m) => { m.open = false; m.querySelector("summary").focus(); });
  });
}
"#;

#[component]
pub(crate) fn Menu(name: String, children: Element) -> Element {
    rsx! {
        details { class: "menu",
            summary { aria_label: "Mais ações: {name}", title: "Mais ações",
                Glyph { icon: Icon::Dots }
            }
            div { {children} }
        }
    }
}

/// Traz para a vista um formulário que acabou de abrir.
pub(crate) fn reveal(event: MountedEvent) {
    spawn(async move {
        // Se a rolagem falhar, o formulário continua aberto.
        let _ = event.scroll_to(ScrollBehavior::Smooth).await;
    });
}
