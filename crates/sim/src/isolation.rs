//! Fixed class obligations observe real service work over the complete run.
//! A pair has two adjacent bits; unused parts and shared non-service resources
//! cannot create a violation.
use cogore_content::{BehaviourKind, LevelSpec};

pub(super) fn class_masks(level: &LevelSpec) -> Vec<u16> {
    if !crate::ext::isolation(level) {
        return Vec::new();
    }
    let mut masks = vec![0; level.traffic.classes.len()];
    for (rule, obligation) in level.isolation_rules.iter().enumerate() {
        for (side, id) in obligation.classes.iter().enumerate() {
            let class = level
                .traffic
                .classes
                .iter()
                .position(|class| class.id == *id)
                .expect("validated isolation class");
            masks[class] |= 1 << (rule * 2 + side);
        }
    }
    masks
}

pub(super) fn record(
    seen: &mut [u16],
    owner: usize,
    classes: &[u16],
    class: usize,
    kind: BehaviourKind,
    work: f64,
) {
    if kind == BehaviourKind::Service
        && work > 0.0
        && let Some(mask) = seen.get_mut(owner)
    {
        *mask |= classes[class];
    }
}

pub(super) fn failed(mask: u16) -> bool {
    (0..6).any(|rule| mask & (3 << (2 * rule)) == 3 << (2 * rule))
}
