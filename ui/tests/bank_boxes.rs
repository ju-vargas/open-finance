//! A lógica da tela das caixinhas do banco (CX11).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::str::FromStr;

use app::{BankPlaceView, GroupMovementKindView, GroupMovementView};
use rust_decimal::Decimal;
use ui::bank_boxes::{
    BankSplitError, PlaceError, check_parts, check_place, movement_label, parse_part, place_label,
};

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

#[test]
fn as_partes_da_divisao_precisam_somar_o_movimento_cx11() {
    assert_eq!(check_parts("400.00", &[dec("250"), dec("150")]), Ok(()));
    assert_eq!(
        check_parts("400.00", &[dec("250"), dec("149.99")]),
        Err(BankSplitError::NotTheMovement)
    );
    assert_eq!(
        check_parts("400.00", &[dec("400")]),
        Err(BankSplitError::NotTheMovement),
        "uma parte só não é divisão"
    );
    assert_eq!(
        check_parts("x", &[dec("1"), dec("1")]),
        Err(BankSplitError::NotTheMovement)
    );
}

#[test]
fn parte_em_branco_e_zero_e_valor_invalido_e_recusado_cx11() {
    assert_eq!(parse_part(""), Ok(None));
    assert_eq!(parse_part("  "), Ok(None));
    assert_eq!(parse_part("0"), Ok(None));
    assert_eq!(parse_part("12,50"), Ok(Some(dec("12.50"))));
    assert_eq!(parse_part("abc"), Err(BankSplitError::InvalidAmount));
}

fn places() -> Vec<BankPlaceView> {
    vec![
        BankPlaceView {
            asset_name: "CDB BANCO X".into(),
            available: "700.00".into(),
            linked: true,
        },
        BankPlaceView {
            asset_name: "LCI BANCO Y".into(),
            available: "10500.00".into(),
            linked: false,
        },
    ]
}

#[test]
fn a_place_shows_its_name_and_what_is_available_nb2() {
    assert_eq!(
        place_label(&places()[1]),
        "LCI BANCO Y · R$ 10.500,00 disponíveis"
    );
}

#[test]
fn the_amount_must_fit_the_chosen_place_nb3() {
    let check = |name: &str, amount: &str| check_place(&places(), name, amount);
    assert_eq!(check("CDB BANCO X", "700,00"), Ok(dec("700.00")));
    assert_eq!(
        check("CDB BANCO X", "700,01"),
        Err(PlaceError::AboveAvailable)
    );
    assert_eq!(check("LCI BANCO Y", "700,01"), Ok(dec("700.01")));
    assert_eq!(check("CDB BANCO X", " "), Err(PlaceError::NoAmount));
    assert_eq!(check("CDB BANCO X", "0"), Err(PlaceError::NoAmount));
    assert_eq!(check("CDB BANCO X", "abc"), Err(PlaceError::InvalidAmount));
    assert_eq!(check("", "10"), Err(PlaceError::NoPlace));
}

#[test]
fn valor_e_sentido_de_mover_mv4() {
    use app::ShareDirection;
    use ui::bank_boxes::{MoveError, parse_move};
    assert_eq!(
        parse_move("1.234,56", "to_box"),
        Ok((dec("1234.56"), ShareDirection::ToBox))
    );
    assert_eq!(
        parse_move("10", "to_outside"),
        Ok((dec("10"), ShareDirection::ToOutside))
    );
    assert_eq!(parse_move("", "to_box"), Err(MoveError::NoAmount));
    assert_eq!(parse_move("0", "to_box"), Err(MoveError::NoAmount));
    assert_eq!(parse_move("abc", "to_box"), Err(MoveError::InvalidAmount));
    assert_eq!(parse_move("10", ""), Err(MoveError::NoDirection));
    assert_eq!(parse_move("10", "outro"), Err(MoveError::NoDirection));
}

#[test]
fn os_rotulos_mostram_o_movimento_cx11() {
    let movement = GroupMovementView {
        number: 3,
        kind: GroupMovementKindView::Application,
        amount: "300.00".into(),
        date: "2026-12-17".into(),
    };
    assert_eq!(movement_label(&movement), "Nova aplicação de R$ 300,00");
    let withdrawal = GroupMovementView {
        kind: GroupMovementKindView::Withdrawal,
        amount: "1234.50".into(),
        ..movement
    };
    assert_eq!(movement_label(&withdrawal), "Resgate de R$ 1.234,50");
}
