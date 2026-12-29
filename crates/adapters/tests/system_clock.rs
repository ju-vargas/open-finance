//! O relógio real: a data de hoje em America/Sao_Paulo (D3, UI1).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use adapters::SystemClock;
use app::Clock;
use time::macros::{date, datetime};

#[test]
fn the_day_turns_at_midnight_in_sao_paulo_not_at_midnight_utc() {
    let clock = SystemClock::new().unwrap();
    // 21h59 em São Paulo: em UTC já é o dia seguinte.
    assert_eq!(
        clock.date_at(datetime!(2026-12-21 00:59 UTC)),
        date!(2026 - 12 - 20)
    );
    assert_eq!(
        clock.date_at(datetime!(2026-12-20 02:59 UTC)),
        date!(2026 - 12 - 19)
    );
    assert_eq!(
        clock.date_at(datetime!(2026-12-20 03:00 UTC)),
        date!(2026 - 12 - 20)
    );
}

#[test]
fn the_time_zone_database_knows_past_daylight_saving_time() {
    // Em dezembro de 2018 havia horário de verão (-02:00): 02h30 UTC era
    // 00h30 do dia 20. Um offset fixo de -03:00 diria dia 19.
    let clock = SystemClock::new().unwrap();
    assert_eq!(
        clock.date_at(datetime!(2018-12-20 02:30 UTC)),
        date!(2018 - 12 - 20)
    );
}

#[test]
fn now_is_an_instant_in_utc_and_today_is_its_local_date() {
    let clock = SystemClock::new().unwrap();
    let now = clock.now();
    assert!(now.offset().is_utc());
    let today = clock.today();
    // Uma virada de dia entre as duas leituras ainda passa.
    let local = clock.date_at(now);
    assert!(today == local || today == local.next_day().unwrap());
}

#[test]
fn the_local_time_is_the_time_in_sao_paulo() {
    let clock = SystemClock::new().unwrap();
    assert_eq!(
        clock.local_at(datetime!(2026-12-20 02:30 UTC)),
        datetime!(2026-12-19 23:30)
    );
    // Horário de verão de 2018: -02:00.
    assert_eq!(
        clock.local_at(datetime!(2018-12-20 02:30 UTC)),
        datetime!(2018-12-20 00:30)
    );
}
