//! Request destinations (`TrafficClass.destination`).
//!
//! A request of a class with a destination takes only links whose target can
//! reach that part, and it ends there. A part with no such link fails the
//! request. A level with no destination makes no state and no change.
use cogore_content::{BoardSnapshot, TrafficClass};

#[derive(Clone, Debug, Default)]
pub(crate) struct Destinations {
    enabled: bool,
    /// Destination part of each class. `usize::MAX`: the part is not on the board.
    part: Vec<Option<usize>>,
    /// For each class with a destination: the parts that can reach it.
    reach: Vec<Vec<bool>>,
    /// Requests of each class that reached the destination.
    reached: Vec<f64>,
    /// Scratch flag of the current sample.
    sample: bool,
}

impl Destinations {
    pub fn new(
        board: &BoardSnapshot,
        classes: &[TrafficClass],
        outgoing: &[Vec<usize>],
        link_targets: impl Fn(usize) -> usize,
    ) -> Result<Self, crate::SimError> {
        if classes.iter().all(|class| class.destination.is_none()) {
            return Ok(Self::default());
        }
        if !crate::ext::ON {
            return Err(crate::ext::needed());
        }
        let parts = board.parts.len();
        let part: Vec<Option<usize>> = classes
            .iter()
            .map(|class| {
                class.destination.as_ref().map(|id| {
                    board
                        .parts
                        .iter()
                        .position(|part| &part.id == id)
                        .unwrap_or(usize::MAX)
                })
            })
            .collect();
        let reach = part
            .iter()
            .map(|destination| {
                let Some(destination) = destination else {
                    return vec![];
                };
                let mut reach = vec![false; parts];
                if *destination < parts {
                    reach[*destination] = true;
                }
                // A fixed point: links into client parts are not in the
                // topological order, so one reverse pass is not enough.
                for _ in 0..=parts {
                    let mut changed = false;
                    for node in 0..parts {
                        if !reach[node]
                            && outgoing[node].iter().any(|edge| reach[link_targets(*edge)])
                        {
                            reach[node] = true;
                            changed = true;
                        }
                    }
                    if !changed {
                        break;
                    }
                }
                reach
            })
            .collect();
        Ok(Self {
            enabled: true,
            part,
            reach,
            reached: vec![0.0; classes.len()],
            sample: false,
        })
    }

    pub fn enabled(&self) -> bool {
        crate::ext::ON && self.enabled
    }

    /// The destination part of a class, if any.
    pub fn of(&self, class: usize) -> Option<usize> {
        if self.enabled() {
            self.part[class]
        } else {
            None
        }
    }

    /// Route factor of a link for a class at a part: 1 when the link target
    /// can reach the destination, 0 at the destination itself or for other links.
    pub fn factor(&self, class: usize, part: usize, target: usize) -> f64 {
        match self.of(class) {
            None => 1.0,
            Some(destination) if destination == part => 0.0,
            Some(_) => f64::from(self.reach[class][target]),
        }
    }

    pub fn begin_sample(&mut self) {
        self.sample = false;
    }
    pub fn mark_reached(&mut self) {
        self.sample = true;
    }
    /// Count one completed sample with its request weight.
    pub fn finish_sample(&mut self, class: usize, weight: f64) {
        if self.enabled() && self.sample {
            self.reached[class] += weight;
        }
    }

    pub fn reached(&self, class: Option<usize>) -> f64 {
        if !self.enabled() {
            return 0.0;
        }
        match class {
            Some(class) => self.reached[class],
            None => self.reached.iter().sum(),
        }
    }

    pub fn carry_from(&mut self, old: &Self) {
        if self.enabled() && old.enabled() {
            self.reached.clone_from(&old.reached);
        }
    }
}

#[cfg(feature = "replay-state")]
mod replay {
    use super::Destinations;
    use crate::replay_codec::{CodecError, Reader, Result, Writer};
    use crate::replay_fields::State;

    /// A level with no destination writes no bytes.
    impl State for Destinations {
        fn save(&self, out: &mut Writer<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for value in &self.reached {
                out.f64(*value)?;
            }
            out.boolean(self.sample)
        }
        fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for _ in &self.reached {
                if !input.f64()?.is_finite() {
                    return Err(CodecError::InvalidValue);
                }
            }
            input.boolean()?;
            Ok(())
        }
        fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for value in &mut self.reached {
                *value = input.f64()?;
            }
            self.sample = input.boolean()?;
            Ok(())
        }
    }
}
