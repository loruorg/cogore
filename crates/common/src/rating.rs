//! Glicko-2 with one completed duel per rating period.
//! Formula source: Mark Glickman, https://www.glicko.net/glicko/glicko2.pdf (2022).
use serde::{Deserialize, Serialize};
const SCALE: f64 = 173.7178;
const TAU: f64 = 0.5;
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Rating {
    pub rating: f64,
    pub deviation: f64,
    pub volatility: f64,
}
impl Default for Rating {
    fn default() -> Self {
        Self {
            rating: 1500.0,
            deviation: 350.0,
            volatility: 0.06,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Game {
    pub opponent: Rating,
    pub score: f64,
}
#[derive(Debug, thiserror::Error)]
#[error("The rating input is invalid.")]
pub struct InvalidRating;
impl Rating {
    fn valid(self) -> bool {
        self.rating.is_finite()
            && self.rating.abs() <= 100_000.0
            && self.deviation.is_finite()
            && self.deviation > 0.0
            && self.deviation <= 350.0
            && self.volatility.is_finite()
            && self.volatility > 0.0
            && self.volatility <= 1.0
    }
    /// Idle rating periods increase uncertainty, with the original 350-point ceiling.
    pub fn idle(self, periods: u32) -> Result<Self, InvalidRating> {
        if !self.valid() {
            return Err(InvalidRating);
        }
        let phi = self.deviation / SCALE;
        Ok(Self {
            deviation: (SCALE
                * (phi * phi + f64::from(periods) * self.volatility * self.volatility).sqrt())
            .min(350.0),
            ..self
        })
    }
    pub fn update(self, games: &[Game]) -> Result<Self, InvalidRating> {
        if !self.valid()
            || games.iter().any(|game| {
                !game.opponent.valid()
                    || !game.score.is_finite()
                    || !(0.0..=1.0).contains(&game.score)
            })
        {
            return Err(InvalidRating);
        }
        if games.is_empty() {
            return self.idle(1);
        }
        let mu = (self.rating - 1500.0) / SCALE;
        let phi = self.deviation / SCALE;
        let mut precision = 0.0;
        let mut improvement = 0.0;
        for game in games {
            let other_mu = (game.opponent.rating - 1500.0) / SCALE;
            let other_phi = game.opponent.deviation / SCALE;
            let g = 1.0 / (1.0 + 3.0 * other_phi * other_phi / std::f64::consts::PI.powi(2)).sqrt();
            let expected = 1.0 / (1.0 + (-g * (mu - other_mu)).exp());
            precision += g * g * expected * (1.0 - expected);
            improvement += g * (game.score - expected);
        }
        if precision <= 0.0 || !precision.is_finite() {
            return Err(InvalidRating);
        }
        let variance = 1.0 / precision;
        let delta = variance * improvement;
        let a = self.volatility.powi(2).ln();
        let f = |x: f64| {
            let exp = x.exp();
            exp * (delta * delta - phi * phi - variance - exp)
                / (2.0 * (phi * phi + variance + exp).powi(2))
                - (x - a) / TAU.powi(2)
        };
        let mut left = a;
        let mut right = if delta * delta > phi * phi + variance {
            (delta * delta - phi * phi - variance).ln()
        } else {
            let mut k = 1_u32;
            while f(a - f64::from(k) * TAU) < 0.0 {
                k += 1;
                if k > 1000 {
                    return Err(InvalidRating);
                }
            }
            a - f64::from(k) * TAU
        };
        let mut fl = f(left);
        let mut fr = f(right);
        let mut iterations = 0;
        while (right - left).abs() > 1e-6 {
            iterations += 1;
            if iterations > 1000 || fr == fl {
                return Err(InvalidRating);
            }
            let middle = left + (left - right) * fl / (fr - fl);
            let fm = f(middle);
            if fm * fr <= 0.0 {
                left = right;
                fl = fr
            } else {
                fl /= 2.0
            }
            right = middle;
            fr = fm;
        }
        let volatility = (left / 2.0).exp();
        let pre = (phi * phi + volatility * volatility).sqrt();
        let next_phi = (1.0 / (1.0 / (pre * pre) + precision)).sqrt();
        let out = Self {
            rating: 1500.0 + SCALE * (mu + next_phi * next_phi * improvement),
            deviation: (SCALE * next_phi).min(350.0),
            volatility,
        };
        if out.valid() {
            Ok(out)
        } else {
            Err(InvalidRating)
        }
    }
    /// A ghost changes only the live player's record, by half the normal change.
    pub fn duel(self, opponent: Rating, score: f64, ghost: bool) -> Result<Self, InvalidRating> {
        let next = self.update(&[Game { opponent, score }])?;
        if ghost {
            Ok(Self {
                rating: self.rating + (next.rating - self.rating) * 0.5,
                deviation: self.deviation + (next.deviation - self.deviation) * 0.5,
                volatility: self.volatility + (next.volatility - self.volatility) * 0.5,
            })
        } else {
            Ok(next)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_glickmans_published_worked_example() {
        let player = Rating {
            rating: 1500.0,
            deviation: 200.0,
            volatility: 0.06,
        };
        let games = [
            (1400.0, 30.0, 1.0),
            (1550.0, 100.0, 0.0),
            (1700.0, 300.0, 0.0),
        ]
        .map(|(rating, deviation, score)| Game {
            opponent: Rating {
                rating,
                deviation,
                volatility: 0.06,
            },
            score,
        });
        let next = player.update(&games).unwrap();
        assert!((next.rating - 1464.06).abs() < 0.01);
        assert!((next.deviation - 151.52).abs() < 0.01);
        assert!((next.volatility - 0.059996).abs() < 0.000001);
    }
    #[test]
    fn ghost_weight_draws_idle_periods_and_extremes_are_bounded() {
        let original = Rating::default();
        let win = original.duel(original, 1.0, false).unwrap();
        let ghost = original.duel(original, 1.0, true).unwrap();
        assert!(
            (ghost.rating - original.rating - (win.rating - original.rating) * 0.5).abs() < 1e-10
        );
        let draw = original.duel(original, 0.5, false).unwrap();
        assert_eq!(draw.rating, 1500.0);
        let idle = win.idle(100).unwrap();
        assert!(idle.deviation >= win.deviation);
        assert!(idle.deviation <= 350.0);
        assert_eq!(idle.rating, win.rating);
        assert!(original.duel(original, f64::NAN, false).is_err());
        assert!(
            Rating {
                deviation: 0.0,
                ..original
            }
            .duel(original, 1.0, false)
            .is_err()
        );
        for score in [0.0, 0.5, 1.0] {
            for difference in [-2000.0, 0.0, 2000.0] {
                assert!(
                    original
                        .duel(
                            Rating {
                                rating: 1500.0 + difference,
                                ..original
                            },
                            score,
                            false
                        )
                        .unwrap()
                        .valid()
                );
            }
        }
    }
}
