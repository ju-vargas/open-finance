//! O avatar no Início: o texto, a gota e quando ela aparece (AV14–AV16).

use app::{AvatarState, AvatarView};

use crate::today::TodayState;

/// "Bem", "Atenção" ou "Mal" (AV14).
pub fn state_label(state: AvatarState) -> &'static str {
    match state {
        AvatarState::Bem => "Bem",
        AvatarState::Atencao => "Atenção",
        AvatarState::Mal => "Mal",
    }
}

fn counted(n: usize, one: &str, many: &str) -> Option<String> {
    match n {
        0 => None,
        1 => Some(format!("1 {one}")),
        _ => Some(format!("{n} {many}")),
    }
}

/// O que não está cumprido, ou "Tudo em dia" (AV14).
pub fn reason(view: &AvatarView) -> String {
    let parts: Vec<String> = [
        (!view.daily_limit_met).then(|| "Limite de hoje estourado".to_owned()),
        counted(
            view.overdue_fixed_bills,
            "conta atrasada",
            "contas atrasadas",
        ),
        counted(
            view.missed_contributions,
            "aporte perdido",
            "aportes perdidos",
        ),
    ]
    .into_iter()
    .flatten()
    .collect();
    if parts.is_empty() {
        "Tudo em dia".to_owned()
    } else {
        parts.join(", ")
    }
}

/// O rótulo da gota para leitores de tela: o estado e o motivo (AV15).
pub fn accessible_label(view: &AvatarView) -> String {
    format!("Avatar: {}. {}", state_label(view.state), reason(view))
}

/// O desenho de um estado, num quadro de 100 × 100 (AV15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drawing {
    /// A classe CSS que dá a cor.
    pub class: &'static str,
    pub body: &'static str,
    pub mouth: &'static str,
    pub eyes_y: &'static str,
}

/// Redonda e sorrindo; ondulada e séria; caída e triste (A3).
pub fn drawing(state: AvatarState) -> Drawing {
    match state {
        AvatarState::Bem => Drawing {
            class: "bem",
            body: "M50 10 C76 10 90 30 90 55 C90 78 72 92 50 92 C28 92 10 78 10 55 C10 30 24 10 50 10 Z",
            mouth: "M36 62 Q50 76 64 62",
            eyes_y: "46",
        },
        AvatarState::Atencao => Drawing {
            class: "atencao",
            body: "M50 12 Q62 6 70 18 Q86 22 86 38 Q96 50 86 62 Q86 80 70 84 Q60 96 50 90 \
                   Q40 96 30 84 Q14 80 14 62 Q4 50 14 38 Q14 22 30 18 Q38 6 50 12 Z",
            mouth: "M38 66 L62 66",
            eyes_y: "48",
        },
        AvatarState::Mal => Drawing {
            class: "mal",
            body: "M50 24 C66 24 72 40 76 56 C80 72 94 80 92 88 C90 94 10 94 8 88 C6 80 20 72 24 56 C28 40 34 24 50 24 Z",
            mouth: "M38 78 Q50 68 62 78",
            eyes_y: "60",
        },
    }
}

/// A gota só aparece ao lado de um valor do dia de verdade (AV16).
pub fn shows_avatar(today: &TodayState) -> bool {
    matches!(
        today,
        TodayState::Normal { .. } | TodayState::NothingLeft { .. }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(daily_limit_met: bool, bills: usize, boxes: usize) -> AvatarView {
        let pending = bills > 0 || boxes > 0;
        let state = match (daily_limit_met, pending) {
            (true, false) => AvatarState::Bem,
            (false, true) => AvatarState::Mal,
            _ => AvatarState::Atencao,
        };
        AvatarView {
            state,
            daily_limit_met,
            overdue_fixed_bills: bills,
            missed_contributions: boxes,
        }
    }

    #[test]
    fn state_labels_are_capitalized() {
        assert_eq!(state_label(AvatarState::Bem), "Bem");
        assert_eq!(state_label(AvatarState::Atencao), "Atenção");
        assert_eq!(state_label(AvatarState::Mal), "Mal");
    }

    #[test]
    fn all_met_reads_tudo_em_dia() {
        assert_eq!(reason(&view(true, 0, 0)), "Tudo em dia");
    }

    #[test]
    fn limit_broken_alone() {
        assert_eq!(reason(&view(false, 0, 0)), "Limite de hoje estourado");
    }

    #[test]
    fn overdue_bills_use_singular_and_plural() {
        assert_eq!(reason(&view(true, 1, 0)), "1 conta atrasada");
        assert_eq!(reason(&view(true, 2, 0)), "2 contas atrasadas");
    }

    #[test]
    fn missed_contributions_use_singular_and_plural() {
        assert_eq!(reason(&view(true, 0, 1)), "1 aporte perdido");
        assert_eq!(reason(&view(true, 0, 3)), "3 aportes perdidos");
    }

    #[test]
    fn bills_and_contributions_are_joined_in_order() {
        assert_eq!(
            reason(&view(true, 1, 2)),
            "1 conta atrasada, 2 aportes perdidos"
        );
    }

    #[test]
    fn mal_lists_the_limit_first() {
        assert_eq!(
            reason(&view(false, 2, 1)),
            "Limite de hoje estourado, 2 contas atrasadas, 1 aporte perdido"
        );
    }

    #[test]
    fn tudo_em_dia_exactly_when_bem() {
        for met in [true, false] {
            for bills in 0..3 {
                for boxes in 0..3 {
                    let v = view(met, bills, boxes);
                    assert_eq!(
                        reason(&v) == "Tudo em dia",
                        v.state == AvatarState::Bem,
                        "{met} {bills} {boxes}"
                    );
                }
            }
        }
    }

    #[test]
    fn accessible_label_has_state_and_reason() {
        assert_eq!(
            accessible_label(&view(true, 1, 0)),
            "Avatar: Atenção. 1 conta atrasada"
        );
        assert_eq!(
            accessible_label(&view(true, 0, 0)),
            "Avatar: Bem. Tudo em dia"
        );
    }

    #[test]
    fn each_state_has_its_own_shape_mouth_and_color() {
        let all = [AvatarState::Bem, AvatarState::Atencao, AvatarState::Mal];
        for a in all {
            for b in all.into_iter().filter(|b| *b != a) {
                let (da, db) = (drawing(a), drawing(b));
                assert_ne!(da.body, db.body);
                assert_ne!(da.mouth, db.mouth);
                assert_ne!(da.class, db.class);
            }
        }
        assert_eq!(drawing(AvatarState::Bem).class, "bem");
        assert_eq!(drawing(AvatarState::Atencao).class, "atencao");
        assert_eq!(drawing(AvatarState::Mal).class, "mal");
    }

    #[test]
    fn drawings_are_closed_paths() {
        for s in [AvatarState::Bem, AvatarState::Atencao, AvatarState::Mal] {
            let d = drawing(s);
            assert!(d.body.starts_with('M') && d.body.ends_with('Z'), "{s:?}");
        }
    }

    #[test]
    fn avatar_shows_only_next_to_a_real_day_value() {
        let normal = TodayState::Normal {
            available: "R$ 10,00".into(),
            limit: "R$ 10,00".into(),
            spent: "R$ 0,00".into(),
        };
        let over = TodayState::NothingLeft {
            limit: "R$ 10,00".into(),
            spent: "R$ 12,00".into(),
            deficit: None,
            over: Some("R$ 2,00".into()),
        };
        assert!(shows_avatar(&normal));
        assert!(shows_avatar(&over));
        assert!(!shows_avatar(&TodayState::NoData));
        assert!(!shows_avatar(&TodayState::Unreadable));
    }
}
