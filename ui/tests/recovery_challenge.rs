//! A confirmação do código de recuperação: 4 caracteres de posições
//! sorteadas (K5, UI6).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

use adapters::{DatabaseKey, RecoveryCode};
use ui::recovery::{Challenge, DATA_CHARACTERS};

fn code(bytes: [u8; 32]) -> RecoveryCode {
    RecoveryCode::of(&DatabaseKey::from_bytes(bytes))
}

/// Os caracteres de dado do código: sem hífens e sem o verificador.
fn data(code: &RecoveryCode) -> Vec<char> {
    let mut chars: Vec<char> = code.as_str().chars().filter(|c| *c != '-').collect();
    chars.pop();
    chars
}

fn answer(challenge: &Challenge, code: &RecoveryCode) -> [String; 4] {
    let data = data(code);
    challenge.ordinals().map(|n| data[n - 1].to_string())
}

#[test]
fn the_code_has_52_data_characters() {
    assert_eq!(data(&code([7u8; 32])).len(), DATA_CHARACTERS);
}

#[test]
fn positions_are_four_distinct_ordinals_among_the_data_characters() {
    let samples = [
        [0u32; 4],
        [u32::MAX; 4],
        [1, 2, 3, 4],
        [51, 50, 49, 48],
        [52, 52, 52, 52],
        [7, 7, 7, 7],
        [123_456_789, 987_654_321, 42, 4_000_000_000],
    ];
    for random in samples {
        let ordinals = Challenge::from_random(random).ordinals();
        for n in ordinals {
            assert!((1..=DATA_CHARACTERS).contains(&n), "{ordinals:?}");
        }
        assert!(ordinals.windows(2).all(|w| w[0] < w[1]), "{ordinals:?}");
    }
}

#[test]
fn different_random_values_give_different_positions() {
    assert_ne!(
        Challenge::from_random([0; 4]).ordinals(),
        Challenge::from_random([51, 50, 49, 48]).ordinals()
    );
}

#[test]
fn the_system_draw_gives_valid_positions() {
    let ordinals = Challenge::draw().unwrap().ordinals();
    assert!(ordinals.windows(2).all(|w| w[0] < w[1]));
    assert!(ordinals.iter().all(|n| (1..=DATA_CHARACTERS).contains(n)));
}

#[test]
fn the_right_characters_confirm_the_code() {
    let code = code([7u8; 32]);
    for random in [[0u32; 4], [u32::MAX; 4], [9, 30, 2, 17]] {
        let challenge = Challenge::from_random(random);
        let typed = answer(&challenge, &code);
        assert!(challenge.check(code.as_str(), &typed));
    }
}

#[test]
fn a_wrong_character_does_not_confirm() {
    let code = code([7u8; 32]);
    let challenge = Challenge::from_random([9, 30, 2, 17]);
    for slot in 0..4 {
        let mut typed = answer(&challenge, &code);
        typed[slot] = if typed[slot] == "Z" {
            "Y".into()
        } else {
            "Z".into()
        };
        assert!(!challenge.check(code.as_str(), &typed), "slot {slot}");
    }
}

#[test]
fn empty_or_longer_answers_do_not_confirm() {
    let code = code([7u8; 32]);
    let challenge = Challenge::from_random([9, 30, 2, 17]);
    let mut typed = answer(&challenge, &code);
    typed[0] = String::new();
    assert!(!challenge.check(code.as_str(), &typed));
    let mut typed = answer(&challenge, &code);
    typed[1] = format!("{}{}", typed[1], typed[1]);
    assert!(!challenge.check(code.as_str(), &typed));
}

#[test]
fn answers_are_read_like_the_code_lowercase_and_look_alikes() {
    // Uma chave de zeros dá um código só de '0'.
    let zeros = code([0u8; 32]);
    let challenge = Challenge::from_random([3, 3, 3, 3]);
    let typed = ["o", "O", "0", " 0 "].map(String::from);
    assert!(challenge.check(zeros.as_str(), &typed));

    // 0x08 0x42 0x10 0x84 0x21 dá oito dígitos 1 seguidos.
    let mut bytes = [0u8; 32];
    for (i, b) in bytes.iter_mut().enumerate().take(30) {
        *b = [0x08, 0x42, 0x10, 0x84, 0x21][i % 5];
    }
    let ones = code(bytes);
    let challenge = Challenge::from_random([0, 0, 0, 0]);
    assert_eq!(challenge.ordinals(), [1, 2, 3, 4]);
    let typed = ["i", "L", "1", "l"].map(String::from);
    assert!(challenge.check(ones.as_str(), &typed));

    let letters = code([7u8; 32]);
    let challenge = Challenge::from_random([9, 30, 2, 17]);
    let typed = answer(&challenge, &letters).map(|s| s.to_lowercase());
    assert!(challenge.check(letters.as_str(), &typed));
}

#[test]
fn the_last_data_character_is_used_never_the_check_character() {
    let code = code([0xA5u8; 32]);
    let challenge = Challenge::from_random([u32::MAX; 4]);
    let data = data(&code);
    let last_ordinal = challenge.ordinals()[3];
    assert!(last_ordinal <= DATA_CHARACTERS);
    let check_char = code.as_str().chars().last().unwrap();
    let typed = answer(&challenge, &code);
    assert!(challenge.check(code.as_str(), &typed));
    if last_ordinal == DATA_CHARACTERS && data[DATA_CHARACTERS - 1] != check_char {
        let mut wrong = typed.clone();
        wrong[3] = check_char.to_string();
        assert!(!challenge.check(code.as_str(), &wrong));
    }
}

#[test]
fn a_code_too_short_never_confirms() {
    let challenge = Challenge::from_random([u32::MAX; 4]);
    let typed = ["A", "B", "C", "D"].map(String::from);
    assert!(!challenge.check("ABCD-EFGH", &typed));
    assert!(!challenge.check("", &typed));
}
