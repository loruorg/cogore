/// REV step k requires 250*k*k XP and ceil(k/2) distinct campaign worlds.
pub fn revision(xp: u64, worlds: u8) -> char {
    let step = (0_u8..=25)
        .rev()
        .find(|step| xp >= 250 * u64::from(*step).pow(2) && worlds >= step.div_ceil(2))
        .unwrap_or(0);
    char::from(b'A' + step)
}

/// RET-04: spaced repetition per concept id. Stability S is in days.
pub const FIRST_STABILITY_DAYS: f64 = 3.0;
pub const MAX_STABILITY_DAYS: f64 = 180.0;
const DAY_SECONDS: f64 = 86_400.0;

/// Mastery = 2^(-elapsed / S). A pass sets it to one.
pub fn mastery(seconds_since_pass: i64, stability_days: f64) -> f64 {
    let stability = stability_days.clamp(FIRST_STABILITY_DAYS, MAX_STABILITY_DAYS);
    2_f64.powf(-(seconds_since_pass.max(0) as f64) / (stability * DAY_SECONDS))
}

/// A concept is due for review when the time since its last pass is more than S.
pub fn due(seconds_since_pass: i64, stability_days: f64) -> bool {
    seconds_since_pass as f64 > stability_days * DAY_SECONDS
}

/// The concept state after one verified run of a level that teaches it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConceptMemory {
    pub stability_days: f64,
    pub last_pass: i64,
    pub reviews: u32,
    pub lapses: u32,
}

/// What one run does to a concept. `previous` is `None` before the first pass.
/// Only a due concept is reviewed: a pass sets S = min(180, S x 2.5) and a
/// failed review sets S = max(3, S / 2). A pass before the concept is due
/// keeps S and restarts the clock. A failure before the first pass or before
/// the concept is due changes nothing.
pub fn review(previous: Option<ConceptMemory>, pass: bool, now: i64) -> Option<ConceptMemory> {
    let Some(old) = previous else {
        return pass.then_some(ConceptMemory {
            stability_days: FIRST_STABILITY_DAYS,
            last_pass: now,
            reviews: 0,
            lapses: 0,
        });
    };
    let is_due = due(now - old.last_pass, old.stability_days);
    match (is_due, pass) {
        (true, true) => Some(ConceptMemory {
            stability_days: (old.stability_days * 2.5).min(MAX_STABILITY_DAYS),
            last_pass: now,
            reviews: old.reviews.saturating_add(1),
            ..old
        }),
        (true, false) => Some(ConceptMemory {
            stability_days: (old.stability_days / 2.0).max(FIRST_STABILITY_DAYS),
            lapses: old.lapses.saturating_add(1),
            ..old
        }),
        (false, true) => Some(ConceptMemory {
            last_pass: now.max(old.last_pass),
            ..old
        }),
        (false, false) => None,
    }
}

/// Season and league scores (RET-16). Each value is a Daily percentile from 0
/// (best) to 100. A missing day counts as nothing, so extra days never lower
/// the score and other levels never change it.
pub const SEASON_DAYS: i64 = 84;
pub const SEASON_BEST: usize = 20;
pub const LEAGUE_BEST: usize = 4;
pub const LEAGUE_SIZE: usize = 30;

/// The mean of the best `count` percentiles, with 100 for each missing day.
/// Lower is better.
pub fn best_mean(percentiles: &[f64], count: usize) -> f64 {
    if count == 0 {
        return 100.0;
    }
    let mut values: Vec<f64> = percentiles
        .iter()
        .copied()
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(0.0, 100.0))
        .collect();
    values.sort_by(f64::total_cmp);
    values.resize(count.max(values.len()), 100.0);
    values.iter().take(count).sum::<f64>() / count as f64
}

/// Season 1 starts on Monday 2026-10-05 at 00:00 UTC. A season has 12 weeks.
pub fn season_epoch() -> time::Date {
    time::Date::from_calendar_date(2026, time::Month::October, 5).expect("valid date")
}

/// The season of a UTC date: number, first day and last day. `None` before season 1.
pub fn season_of(date: time::Date) -> Option<(u32, time::Date, time::Date)> {
    let days = (date - season_epoch()).whole_days();
    if days < 0 {
        return None;
    }
    let index = days / SEASON_DAYS;
    let start = season_epoch() + time::Duration::days(index * SEASON_DAYS);
    Some((
        u32::try_from(index + 1).ok()?,
        start,
        start + time::Duration::days(SEASON_DAYS - 1),
    ))
}

/// The first and last day of a season number.
pub fn season_days(season: u32) -> Option<(time::Date, time::Date)> {
    let start =
        season_epoch() + time::Duration::days(i64::from(season.checked_sub(1)?) * SEASON_DAYS);
    Some((start, start + time::Duration::days(SEASON_DAYS - 1)))
}

/// The Daily percentile of a rank among `total` players: 0 is first, 100 is last.
pub fn daily_percentile(rank: u64, total: u64) -> f64 {
    if total <= 1 {
        return 0.0;
    }
    (rank.saturating_sub(1).min(total - 1)) as f64 / (total - 1) as f64 * 100.0
}

#[cfg(test)]
mod tests {
    use super::*;
    const DAY: i64 = 86_400;
    #[test]
    fn revision_requires_both_experience_and_breadth() {
        assert_eq!(revision(0, 0), 'A');
        assert_eq!(revision(250, 0), 'A');
        assert_eq!(revision(250, 1), 'B');
        assert_eq!(revision(1000, 1), 'C');
        assert_eq!(revision(156250, 12), 'Y');
        assert_eq!(revision(156250, 13), 'Z');
    }
    #[test]
    fn mastery_halves_after_one_stability() {
        assert_eq!(mastery(0, 3.0), 1.0);
        assert_eq!(mastery(3 * DAY, 3.0), 0.5);
        assert_eq!(mastery(6 * DAY, 3.0), 0.25);
        assert_eq!(mastery(-1, 3.0), 1.0);
        assert!((mastery(15 * DAY / 2, 7.5) - 0.5).abs() < 1e-12);
    }
    #[test]
    fn review_intervals_grow_3_7_5_18_75_and_a_failure_halves() {
        let first = review(None, true, 0).unwrap();
        assert_eq!(first.stability_days, 3.0);
        assert!(!due(3 * DAY, 3.0));
        assert!(due(3 * DAY + 1, 3.0));
        // A pass before the concept is due is not a review.
        let early = review(Some(first), true, DAY).unwrap();
        assert_eq!(early.stability_days, 3.0);
        assert_eq!(early.last_pass, DAY);
        assert_eq!(review(Some(first), false, DAY), None);
        let second = review(Some(first), true, 3 * DAY + 1).unwrap();
        assert_eq!(second.stability_days, 7.5);
        let third = review(Some(second), true, second.last_pass + 8 * DAY).unwrap();
        assert_eq!(third.stability_days, 18.75);
        assert_eq!(third.reviews, 2);
        let failed = review(Some(third), false, third.last_pass + 19 * DAY).unwrap();
        assert_eq!(failed.stability_days, 9.375);
        assert_eq!(failed.last_pass, third.last_pass);
        assert_eq!(failed.lapses, 1);
        let floor = review(Some(first), false, 4 * DAY).unwrap();
        assert_eq!(floor.stability_days, 3.0);
        let mut capped = first;
        capped.stability_days = 100.0;
        assert_eq!(
            review(Some(capped), true, 101 * DAY)
                .unwrap()
                .stability_days,
            180.0
        );
        assert_eq!(review(None, false, 0), None);
    }
    #[test]
    fn season_score_ignores_extra_days_and_missing_days_cost_little() {
        let steady = vec![10.0; 60];
        assert_eq!(best_mean(&steady, SEASON_BEST), 10.0);
        // Grinding: more days at the same level do not change the score.
        let mut more = steady.clone();
        more.extend([10.0; 24]);
        assert_eq!(best_mean(&more, SEASON_BEST), 10.0);
        // Missing 10 of 84 days still leaves 20 good days.
        assert_eq!(best_mean(&steady[..50], SEASON_BEST), 10.0);
        // Only 4 days of play counts the other 16 as last place.
        assert_eq!(best_mean(&[0.0; 4], SEASON_BEST), 80.0);
        assert_eq!(best_mean(&[5.0, 1.0, 9.0, 3.0, 50.0], LEAGUE_BEST), 4.5);
        assert_eq!(best_mean(&[], LEAGUE_BEST), 100.0);
        assert_eq!(daily_percentile(1, 100), 0.0);
        assert_eq!(daily_percentile(100, 100), 100.0);
        assert_eq!(daily_percentile(1, 1), 0.0);
    }
    #[test]
    fn seasons_have_twelve_weeks_from_the_epoch() {
        let epoch = season_epoch();
        assert_eq!(epoch.weekday(), time::Weekday::Monday);
        assert_eq!(season_of(epoch.previous_day().unwrap()), None);
        let (n, start, end) = season_of(epoch).unwrap();
        assert_eq!((n, start), (1, epoch));
        assert_eq!((end - start).whole_days(), 83);
        assert_eq!(season_of(end).unwrap().0, 1);
        let (n, start, _) = season_of(end.next_day().unwrap()).unwrap();
        assert_eq!(n, 2);
        assert_eq!(start.weekday(), time::Weekday::Monday);
        assert_eq!(season_days(2).unwrap().0, start);
        assert_eq!(season_days(0), None);
    }
}
