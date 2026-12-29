//! O zoom da janela com Ctrl +, Ctrl − e Ctrl 0 (ZM2).

use dioxus::prelude::*;

/// A porcentagem e o fator que a janela recebe.
const LEVELS: [(u16, f64); 11] = [
    (50, 0.5),
    (67, 0.67),
    (80, 0.8),
    (90, 0.9),
    (100, 1.0),
    (110, 1.1),
    (125, 1.25),
    (140, 1.4),
    (150, 1.5),
    (175, 1.75),
    (200, 2.0),
];
const NORMAL: usize = 4;

/// A primeira mensagem é o zoom guardado; as outras, as teclas. O que volta é
/// o zoom a guardar. Texto fixo, sem nenhum dado do app.
const SCRIPT: &str = r#"
dioxus.send(localStorage.getItem("zoom") ?? "");
addEventListener("keydown", (e) => {
  if (!e.ctrlKey || e.altKey || !["+", "=", "-", "0"].includes(e.key)) { return; }
  e.preventDefault();
  dioxus.send(e.key);
});
while (true) { localStorage.setItem("zoom", await dioxus.recv()); }
"#;

/// Um dos passos de `LEVELS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zoom(usize);

impl Default for Zoom {
    fn default() -> Self {
        Self(NORMAL)
    }
}

impl Zoom {
    /// Um valor que não é um dos passos vira o normal.
    pub fn from_saved(text: &str) -> Self {
        LEVELS
            .iter()
            .position(|(percent, _)| percent.to_string() == text)
            .map_or_else(Self::default, Self)
    }

    pub fn after_key(self, key: &str) -> Self {
        match key {
            "+" | "=" => Self(self.0.saturating_add(1).min(LEVELS.len().saturating_sub(1))),
            "-" => Self(self.0.saturating_sub(1)),
            "0" => Self::default(),
            _ => self,
        }
    }

    fn level(self) -> (u16, f64) {
        LEVELS.get(self.0).copied().unwrap_or((100, 1.0))
    }

    pub fn percent(self) -> u16 {
        self.level().0
    }
}

/// Liga o zoom à janela enquanto o componente existir.
pub fn use_zoom() {
    use_future(|| async {
        let window = dioxus::desktop::window();
        let mut script = document::eval(SCRIPT);
        let Ok(saved) = script.recv::<String>().await else {
            return;
        };
        let mut zoom = Zoom::from_saved(&saved);
        window.set_zoom_level(zoom.level().1);
        while let Ok(key) = script.recv::<String>().await {
            zoom = zoom.after_key(&key);
            window.set_zoom_level(zoom.level().1);
            // Se não der para guardar, o zoom vale até fechar o app.
            let _ = script.send(zoom.percent().to_string());
        }
    });
}
