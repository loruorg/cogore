//! Bot checks for classes with `automated: true`.
//!
//! A level with no automated class makes no state here and changes no result.
//! The module makes no random draw.
//!
//! Laws:
//! - A bot check (`sec.bot`) rejects its `blockRate` share of the requests of
//!   an automated class and its `falsePositiveRate` share of other requests.
//!   Both props are facts of the check. Rejected requests fail.
//! - `blockRate` metric: requests of the automated classes that bot checks
//!   rejected, over all requests of those classes.
use cogore_content::{BoardSnapshot, LevelSpec};

use crate::board_check::number;

#[derive(Clone, Debug, Default)]
pub(crate) struct Bots {
    enabled: bool,
    automated: Vec<bool>,
    /// Per part: a bot check with its block and false positive shares.
    check: Vec<Option<(f64, f64)>>,
    /// Per class: requests that a bot check rejected.
    blocked: Vec<f64>,
}

impl Bots {
    pub fn new(level: &LevelSpec, board: &BoardSnapshot) -> Result<Self, crate::SimError> {
        let classes = &level.traffic.classes;
        if !classes.iter().any(|class| class.automated) {
            return Ok(Self::default());
        }
        if !crate::ext::ON {
            return Err(crate::ext::needed());
        }
        Ok(Self {
            enabled: true,
            automated: classes.iter().map(|class| class.automated).collect(),
            check: board
                .parts
                .iter()
                .map(|part| {
                    (part.part_type == "sec.bot").then(|| {
                        (
                            number(&part.props, "blockRate", 0.95).clamp(0.0, 1.0),
                            number(&part.props, "falsePositiveRate", 0.005).clamp(0.0, 1.0),
                        )
                    })
                })
                .collect(),
            blocked: vec![0.0; classes.len()],
        })
    }

    pub fn enabled(&self) -> bool {
        crate::ext::ON && self.enabled
    }

    pub fn carry_from(&mut self, old: &Self) {
        if self.enabled() && old.enabled() {
            self.blocked.clone_from(&old.blocked);
        }
    }

    /// Share of the requests of a class that this part rejects as bots.
    pub fn reject(&self, part: usize, class: usize) -> Option<f64> {
        let (block, false_positive) = (*self.check.get(part)?)?;
        Some(if self.automated[class] {
            block
        } else {
            false_positive
        })
    }

    pub fn record(&mut self, class: usize, rejected: f64) {
        self.blocked[class] += rejected;
    }

    /// Blocked share of the automated requests of one class, or of all
    /// automated classes. `requests` gives the requests of a class.
    pub fn block_rate(&self, class: Option<usize>, requests: impl Fn(usize) -> f64) -> f64 {
        let (mut blocked, mut total) = (0.0, 0.0);
        for index in 0..self.automated.len() {
            if self.automated[index] && class.is_none_or(|class| class == index) {
                blocked += self.blocked[index];
                total += requests(index);
            }
        }
        if total > 0.0 { blocked / total } else { 0.0 }
    }

    /// The first bot check on the board, for the postmortem.
    pub fn checker(&self) -> Option<usize> {
        self.check.iter().position(Option::is_some)
    }
}

#[cfg(feature = "replay-state")]
mod replay {
    use super::Bots;
    use crate::replay_codec::{CodecError, Reader, Result, Writer};
    use crate::replay_fields::State;

    /// A level with no automated class writes no bytes.
    impl State for Bots {
        fn save(&self, out: &mut Writer<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for value in &self.blocked {
                out.f64(*value)?;
            }
            Ok(())
        }
        fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for _ in &self.blocked {
                if !input.f64()?.is_finite() {
                    return Err(CodecError::InvalidValue);
                }
            }
            Ok(())
        }
        fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for value in &mut self.blocked {
                *value = input.f64()?;
            }
            Ok(())
        }
    }
}
