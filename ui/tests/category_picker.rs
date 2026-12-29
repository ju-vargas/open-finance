//! A linha de um gasto com "Trocar categoria" (TC3).

use app::ExpenseKey;
use ui::category_picker::{is_same_category, row_key};

#[test]
fn the_row_key_follows_the_expense_and_not_the_position() {
    let bank = ExpenseKey::Transaction("1".into());
    let cash = ExpenseKey::CashExpense("1".into());
    assert_eq!(row_key(Some(&bank), 0), row_key(Some(&bank), 5));
    assert_ne!(row_key(Some(&bank), 0), row_key(Some(&cash), 0));
    assert_ne!(row_key(None, 0), row_key(None, 1));
}

#[test]
fn the_current_category_is_found_in_any_case() {
    assert!(is_same_category("Mercado", " MERCADO "));
    assert!(!is_same_category("Mercado", "Lazer"));
}

#[test]
fn the_picker_says_how_far_the_change_goes() {
    use ui::category_picker::reach;
    assert_eq!(
        reach(Some("SUPER ESTACAO"), false),
        "Vale para todas as compras de SUPER ESTACAO, as de antes e as próximas, menos as que você mudou sozinhas."
    );
    assert_eq!(
        reach(Some("SUPER ESTACAO"), true),
        "Vale só para esta compra. Nenhuma regra muda a categoria dela."
    );
    assert_eq!(reach(None, false), "Vale só para este gasto.");
}

#[test]
fn the_note_follows_the_name_of_the_purchase_ng1() {
    use ui::note::titled;
    assert_eq!(titled(Some("AMAZON"), Some("fone")), "AMAZON · fone");
    assert_eq!(titled(Some("AMAZON"), None), "AMAZON");
    assert_eq!(titled(Some(""), Some("fone")), "Sem descrição · fone");
    assert_eq!(titled(None, None), "Sem descrição");
}
