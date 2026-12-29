//! O DailyLimit do mês de hoje e as categorias, criados sob demanda.

use daily_limit::{
    DailyLimit, DailyLimitId, DailyLimitRepository, RepositoryError, SpendingCategory,
    SpendingCategoryId, SpendingCategoryRepository, YearMonth,
};
use time::{Date, OffsetDateTime};

use crate::reactions::{Failure, MAX_ATTEMPTS, RefusalReason};

/// Só BRL (I5).
pub(crate) const CURRENCY: &str = "BRL";
/// Quantos meses para trás procurar o DailyLimit anterior (D9).
const LOOKBACK_MONTHS: usize = 12;

/// Meses do histórico: o atual e os 3 da média (VS2).
const HISTORY_MONTHS: usize = 4;

/// Quantos meses seguintes mostram as parcelas já conhecidas (PI2).
const NEXT_MONTHS: usize = 2;

/// Os 2 meses depois de `current`, em ordem (PI2).
pub(crate) fn next_months(current: YearMonth) -> Vec<YearMonth> {
    let next = |m: &YearMonth| {
        Date::from_calendar_date(m.year(), m.month(), m.last_day())
            .ok()?
            .next_day()
            .map(YearMonth::of)
    };
    std::iter::successors(next(&current), next)
        .take(NEXT_MONTHS)
        .collect()
}

/// O mês `current` e os 3 anteriores, do mais antigo para o atual (VS2, EX2).
pub(crate) fn recent_months(current: YearMonth) -> Vec<YearMonth> {
    let mut months: Vec<YearMonth> = std::iter::successors(Some(current), YearMonth::previous)
        .take(HISTORY_MONTHS)
        .collect();
    months.reverse();
    months
}

/// O mês pedido (AAAA-MM), se for um de `months`; senão, `current` (EX2).
pub(crate) fn chosen_month(
    month: Option<&str>,
    months: &[YearMonth],
    current: YearMonth,
) -> YearMonth {
    month
        .and_then(|m| YearMonth::try_from(m.to_owned()).ok())
        .filter(|m| months.contains(m))
        .unwrap_or(current)
}

/// O DailyLimit do mês de `today`, já virado para `today`. Cria o do mês, se
/// ainda não existe, a partir do mais recente anterior (D9). Um por mês: se
/// outra chamada criar antes, usa o dela.
pub fn current_daily_limit(
    repo: &(impl DailyLimitRepository + ?Sized),
    today: Date,
    now: OffsetDateTime,
) -> Result<DailyLimit, Failure> {
    let month = YearMonth::of(today);
    for _ in 0..MAX_ATTEMPTS {
        let result = match repo.by_month(month).map_err(technical)? {
            Some(mut dl) => {
                if dl.today() >= today {
                    return Ok(dl);
                }
                dl.advance_day(today, now).map_err(|_| Failure::Technical)?;
                repo.save(&mut dl).map(|()| dl)
            }
            None => {
                let id = DailyLimitId::for_month(month);
                let mut dl = match previous(repo, month)? {
                    Some(p) => DailyLimit::start_next(id, month, today, &p, now),
                    None => DailyLimit::start(id, month, today, CURRENCY, now),
                }
                .map_err(|_| Failure::Technical)?;
                repo.add(&mut dl).map(|()| dl)
            }
        };
        match result {
            Ok(dl) => return Ok(dl),
            Err(RepositoryError::Conflict | RepositoryError::AlreadyExists) => {}
            Err(_) => return Err(Failure::Technical),
        }
    }
    Err(Failure::Technical)
}

fn previous(
    repo: &(impl DailyLimitRepository + ?Sized),
    month: YearMonth,
) -> Result<Option<DailyLimit>, Failure> {
    for m in std::iter::successors(month.previous(), YearMonth::previous).take(LOOKBACK_MONTHS) {
        if let Some(dl) = repo.by_month(m).map_err(technical)? {
            return Ok(Some(dl));
        }
    }
    Ok(None)
}

/// A categoria com esse nome (sem diferenciar maiúsculas), criada se não
/// existe. Uma por nome: se outra chamada criar antes, usa a dela.
pub fn spending_category_named(
    repo: &(impl SpendingCategoryRepository + ?Sized),
    name: &str,
) -> Result<SpendingCategory, Failure> {
    let refused = |e| Failure::Refused(RefusalReason::SpendingCategory(e));
    let id = SpendingCategoryId::new(&name.trim().to_lowercase())
        .map_err(|_| Failure::Refused(RefusalReason::Translation))?;
    let new = SpendingCategory::new(id, name, CURRENCY).map_err(refused)?;
    for _ in 0..MAX_ATTEMPTS {
        if let Some(existing) = repo.by_name(name).map_err(technical)? {
            return Ok(existing);
        }
        let mut category = new.clone();
        match repo.add(&mut category) {
            Ok(()) => return Ok(category),
            Err(RepositoryError::AlreadyExists) => {}
            Err(_) => return Err(Failure::Technical),
        }
    }
    Err(Failure::Technical)
}

fn technical(_: RepositoryError) -> Failure {
    Failure::Technical
}
