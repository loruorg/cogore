//! User sessions at balancers, for classes with `sessions` facts.
//!
//! A level with no session facts makes no state here and changes no result.
//! The module makes no random draw of its own.
//!
//! Laws (at each balancer, per class with sessions):
//! - Each backend is the home of a share of the sessions. New sessions get a
//!   home by the normal split of the balancer. Old sessions end at the pace
//!   of `seconds`, so the home shares move toward the normal split.
//! - When a backend leaves the split (failed or removed by a health check),
//!   its sessions move to the other backends by the normal split, and stay
//!   there when it comes back.
//! - A balancer with `stickySessions` sends `share` of the requests to their
//!   home: the split is `share x home + (1 - share) x normal`.
//! - A balancer without stickiness sends requests by the normal split. A
//!   request of an old session that lands on a backend with local sessions
//!   (`stateless` false and `sessionStore` local) that is not its home fails:
//!   the share is `share x (1 - home share of that backend)`.
use cogore_content::{BehaviourKind, BoardSnapshot, LevelSpec};

use crate::{
    board_check::{flag, text},
    resources::Resources,
};

#[derive(Clone, Debug, Default)]
pub(crate) struct Sessions {
    enabled: bool,
    classes: usize,
    /// Per class: (share, seconds).
    spec: Vec<Option<(f64, f64)>>,
    /// Per part: a balancer, and its stickiness.
    balancer: Vec<bool>,
    sticky: Vec<bool>,
    /// Per part: the backend keeps sessions in local memory.
    local: Vec<bool>,
    /// Per balancer part and class: home share for each outgoing link, in
    /// the order of the outgoing links. Empty until the first tick.
    home: Vec<Vec<f64>>,
    part_ids: Vec<String>,
}

impl Sessions {
    pub fn new(
        level: &LevelSpec,
        board: &BoardSnapshot,
        data: &Resources,
    ) -> Result<Self, crate::SimError> {
        let traffic = &level.traffic.classes;
        if traffic.iter().all(|class| class.sessions.is_none()) {
            return Ok(Self::default());
        }
        if !crate::ext::ON {
            return Err(crate::ext::needed());
        }
        let classes = traffic.len();
        let balancer: Vec<bool> = board
            .parts
            .iter()
            .map(|part| data.catalog.parts[&part.part_type].behaviour == BehaviourKind::Lb)
            .collect();
        Ok(Self {
            enabled: true,
            classes,
            spec: traffic
                .iter()
                .map(|class| {
                    class
                        .sessions
                        .as_ref()
                        .map(|sessions| (sessions.share.clamp(0.0, 1.0), sessions.seconds.max(1.0)))
                })
                .collect(),
            sticky: board
                .parts
                .iter()
                .zip(&balancer)
                .map(|(part, lb)| *lb && flag(&part.props, "stickySessions", false))
                .collect(),
            local: board
                .parts
                .iter()
                .map(|part| {
                    !flag(&part.props, "stateless", true)
                        && text(&part.props, "sessionStore", "local") == "local"
                })
                .collect(),
            home: vec![vec![]; board.parts.len() * classes],
            part_ids: board.parts.iter().map(|part| part.id.clone()).collect(),
            balancer,
        })
    }

    pub fn enabled(&self) -> bool {
        crate::ext::ON && self.enabled
    }

    /// Keeps home shares of balancers that stay with the same links.
    pub fn carry_from(&mut self, old: &Self, same_links: impl Fn(usize, usize) -> bool) {
        if !self.enabled() || !old.enabled() {
            return;
        }
        for (part, id) in self.part_ids.iter().enumerate() {
            if let Some(previous) = old.part_ids.iter().position(|old_id| old_id == id)
                && same_links(previous, part)
            {
                for class in 0..self.classes.min(old.classes) {
                    self.home[part * self.classes + class]
                        .clone_from(&old.home[previous * old.classes + class]);
                }
            }
        }
    }

    /// Changes the normal split `weights` of a balancer for one class.
    pub fn route(&mut self, part: usize, class: usize, weights: &mut [f64], dt: f64) {
        if !self.balancer.get(part).copied().unwrap_or(false) {
            return;
        }
        let Some((share, seconds)) = self.spec[class] else {
            return;
        };
        let total: f64 = weights.iter().sum();
        if total <= 0.0 {
            return;
        }
        let home = &mut self.home[part * self.classes + class];
        if home.len() != weights.len() {
            home.clear();
            home.extend(weights.iter().map(|weight| weight / total));
        }
        let moved: f64 = home
            .iter()
            .zip(weights.iter())
            .filter(|(_, weight)| **weight <= 0.0)
            .map(|(home, _)| *home)
            .sum();
        let pace = (dt / seconds).min(1.0);
        for (value, weight) in home.iter_mut().zip(weights.iter()) {
            let normal = weight / total;
            if *weight <= 0.0 {
                *value = 0.0;
            } else {
                *value += moved * normal;
            }
            *value += (normal - *value) * pace;
        }
        if self.sticky[part] {
            for (weight, value) in weights.iter_mut().zip(home.iter()) {
                *weight = share * value + (1.0 - share) * *weight / total;
            }
        }
    }

    /// Share of the requests at this backend that fail because the session
    /// lives on another node. `position` is the outgoing link of the balancer.
    pub fn lost_share(&self, part: usize, class: usize, position: usize, target: usize) -> f64 {
        if !self.balancer.get(part).copied().unwrap_or(false)
            || self.sticky[part]
            || !self.local[target]
        {
            return 0.0;
        }
        let Some((share, _)) = self.spec[class] else {
            return 0.0;
        };
        let home = self.home[part * self.classes + class]
            .get(position)
            .copied()
            .unwrap_or(1.0);
        share * (1.0 - home).clamp(0.0, 1.0)
    }
}

#[cfg(feature = "replay-state")]
mod replay {
    use super::Sessions;
    use crate::replay_codec::{CodecError, Reader, Result, Writer};
    use crate::replay_fields::State;

    /// A level with no session facts writes no bytes. Each list writes its
    /// length first, because a list is empty until its first tick.
    impl State for Sessions {
        fn save(&self, out: &mut Writer<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for home in &self.home {
                out.u32(u32::try_from(home.len()).map_err(|_| CodecError::InvalidValue)?)?;
                for value in home {
                    out.f64(*value)?;
                }
            }
            Ok(())
        }
        fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for _ in &self.home {
                let count = input.u32()? as usize;
                if count > 1500 {
                    return Err(CodecError::InvalidValue);
                }
                for _ in 0..count {
                    if !input.f64()?.is_finite() {
                        return Err(CodecError::InvalidValue);
                    }
                }
            }
            Ok(())
        }
        fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for home in &mut self.home {
                let count = input.u32()? as usize;
                home.clear();
                for _ in 0..count {
                    home.push(input.f64()?);
                }
            }
            Ok(())
        }
    }
}
