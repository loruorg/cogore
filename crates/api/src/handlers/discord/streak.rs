use super::{
    db,
    interaction::{Call, button, private, private_with, row},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use time::{Date, format_description::well_known::Iso8601};

const SETTINGS: &str = "https://cogore.com/settings#discord";
const MAX_FREEZES: u32 = 2;
const DAYS_PER_FREEZE: u32 = 7;

/// The same rules as `streakOf` in `packages/study/src/game/streak.ts`: a missed day
/// costs a freeze, and 7 active days give a new one. Returns the days and the freezes.
fn streak(active: &BTreeSet<Date>, today: Date) -> (u32, u32) {
    let (mut run, mut freezes, mut toward) = (0, 1, 0);
    let mut day = active.first().copied().unwrap_or(today);
    while day <= today {
        if active.contains(&day) {
            run += 1;
            if freezes < MAX_FREEZES {
                toward += 1;
                if toward == DAYS_PER_FREEZE {
                    freezes += 1;
                    toward = 0;
                }
            }
        } else if day < today && run > 0 {
            if freezes > 0 {
                freezes -= 1;
            } else {
                (run, freezes, toward) = (0, 1, 0);
            }
        }
        let Some(next) = day.next_day() else { break };
        day = next;
    }
    (run, freezes)
}

/// Level 1 starts at 0 XP, level 2 at 100, level 3 at 300.
fn level(xp: f64) -> u32 {
    ((1.0 + (1.0 + 4.0 * xp / 50.0).sqrt()) / 2.0).floor() as u32
}

fn describe(days: &[(String, f64)], utc: Date) -> String {
    let total: f64 = days.iter().map(|(_, xp)| xp).sum();
    // The site counts days at the place of the learner, which can be one day ahead of UTC.
    let limit = utc.next_day().unwrap_or(utc);
    let oldest = utc - time::Duration::days(3660);
    let active: BTreeSet<Date> = days
        .iter()
        .filter(|(_, xp)| *xp > 0.0)
        .filter_map(|(day, _)| Date::parse(day, &Iso8601::DATE).ok())
        .filter(|day| (oldest..=limit).contains(day))
        .collect();
    let today = active.last().copied().unwrap_or(utc).max(utc);
    let (run, freezes) = streak(&active, today);
    let run = match run {
        0 => "No streak at the moment. Any point starts a new one.".to_owned(),
        1 => "**1 day** in your streak.".to_owned(),
        _ => format!("**{run} days** in your streak."),
    };
    let freezes = match freezes {
        0 => "No freeze left.".to_owned(),
        1 => "1 freeze for a missed day.".to_owned(),
        _ => format!("{freezes} freezes for missed days."),
    };
    format!("{run} {freezes}\n{total:.0} XP, level {}.", level(total))
}

pub(super) async fn show(call: &Call<'_>) -> db::Result<Value> {
    let user = db::account(&mut *call.pool.acquire().await?, call.member).await?;
    let Some(user) = user else {
        return Ok(private(format!(
            "Connect your Discord account to Cogore to see your streak here: {SETTINGS}"
        )));
    };
    let days = db::study_days(call.pool, user).await?;
    Ok(private_with(
        describe(&days, call.day),
        json!([row(vec![button("Disconnect", "unlink")])]),
    ))
}

pub(super) async fn disconnect(call: &Call<'_>) -> db::Result<Value> {
    let user = db::account(&mut *call.pool.acquire().await?, call.member).await?;
    if let Some(user) = user {
        db::unlink(call.pool, user).await?;
    }
    Ok(json!({"type": 7, "data": {
        "content": "Disconnected. Cogore deleted your Discord ID from your account.",
        "components": [],
    }}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn streak_and_level_follow_the_rules_of_the_site() {
        let start = date!(2026 - 12 - 01);
        let days = |list: &[i64]| -> BTreeSet<Date> {
            list.iter()
                .map(|n| start + time::Duration::days(*n))
                .collect()
        };
        let at = |n| start + time::Duration::days(n);
        assert_eq!(streak(&days(&[]), at(0)), (0, 1));
        assert_eq!(streak(&days(&[0, 1, 2]), at(3)), (3, 1));
        // One missed day uses the first freeze, the next one ends the streak.
        assert_eq!(streak(&days(&[0, 1, 3]), at(3)), (3, 0));
        assert_eq!(streak(&days(&[0, 1, 4]), at(4)), (1, 1));
        assert_eq!(streak(&days(&[0, 1, 2, 3, 4, 5, 6]), at(6)), (7, 2));
        assert_eq!([0.0, 99.0, 100.0, 300.0, 600.0].map(level), [1, 1, 2, 3, 4]);
    }

    #[test]
    fn a_learner_ahead_of_utc_keeps_the_day() {
        let days = vec![("2026-12-29".into(), 10.0), ("2026-12-30".into(), 40.0)];
        let text = describe(&days, date!(2026 - 12 - 29));
        assert!(text.starts_with("**2 days**"), "{text}");
        assert!(text.ends_with("50 XP, level 1."), "{text}");
    }
}
