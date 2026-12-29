//! Os textos do teto da fatura (BC16).

use app::{BillCeilingView, CeilingStatus};
use time::macros::date;
use ui::bill_ceiling::ceiling_message;

#[test]
fn each_status_says_what_to_do() {
    let mut c = BillCeilingView {
        card_id: "nu".into(),
        card_name: "Nu".into(),
        closing: date!(2027 - 01 - 04),
        amount: "1000.00".into(),
        automatic: "1000.00".into(),
        purchases: "400.00".into(),
        coming: "0.00".into(),
        committed: "400.00".into(),
        left: "600.00".into(),
        left_per_day: "85.71".into(),
        days_left: 7,
        expected: "450.00".into(),
        status: CeilingStatus::Within,
    };
    assert_eq!(
        ceiling_message(&c),
        (
            "No ritmo: ainda cabem R$ 600,00, ou R$ 85,71 por dia até 3 de janeiro.".to_owned(),
            false
        )
    );
    c.left = "0.00".into();
    assert_eq!(
        ceiling_message(&c),
        (
            "O teto já foi todo usado. A fatura fecha em 4 de janeiro.".to_owned(),
            true
        )
    );
    c.left = "600.00".into();
    c.status = CeilingStatus::AheadOfPace;
    let (text, warns) = ceiling_message(&c);
    assert!(warns && text.contains("previa R$ 450,00") && text.contains("até R$ 85,71 por dia"));
    c.status = CeilingStatus::Exceeded;
    c.left = "-200.00".into();
    assert_eq!(
        ceiling_message(&c),
        ("Você passou R$ 200,00 do teto.".to_owned(), true)
    );
}
