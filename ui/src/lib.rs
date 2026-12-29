//! A interface desktop (Dioxus). Chama só os serviços de `app` e as funções
//! de inicialização de `adapters` (S1, UI4). A lógica das telas fica em
//! funções testáveis, fora dos componentes.
#![forbid(unsafe_code)]

pub mod analysis;
pub mod avatar;
pub mod bank_boxes;
mod bank_tabs;
pub mod bill_ceiling;
mod boxes_tab;
pub mod calendar;
pub mod card_budget;
pub mod cards;
pub mod categories;
pub mod category_picker;
mod category_rules;
pub mod chart;
pub mod chat;
pub mod entries;
mod form_state;
pub mod goals;
mod goals_tabs;
pub mod home;
pub mod installment_chart;
pub mod later_bills;
mod money_tabs;
pub mod note;
pub mod recovery;
pub mod settings;
mod settings_tab;
mod start_tab;
pub mod startup;
pub mod statement;
pub mod sync;
pub mod today;
pub mod upcoming;
pub mod view;
pub mod wealth;
pub mod widgets;
pub mod zoom;
