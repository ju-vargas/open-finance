//! O executável: abre a janela e entrega a inicialização à interface.
#![forbid(unsafe_code)]

use dioxus::desktop::{Config, LogicalSize, WindowBuilder};

fn main() {
    let window = WindowBuilder::new()
        .with_title("Finanças")
        .with_inner_size(LogicalSize::new(1280.0, 900.0));
    dioxus::LaunchBuilder::desktop()
        .with_cfg(Config::new().with_window(window).with_menu(None))
        .launch(ui::view::Root);
}
