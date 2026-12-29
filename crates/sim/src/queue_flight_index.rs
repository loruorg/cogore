//! Derived search keys over the queue's exact insertion order.
//! This index owns no flights and stores no replay state.

pub(super) const NONE: u32 = u32::MAX;
const HAS_LEASE: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Node {
    left: u32,
    right: u32,
    parent: u32,
    height: u8,
    flags: u8,
    reserved: u16,
    finish: f64,
    lease: f64,
}
impl Default for Node {
    fn default() -> Self {
        Self {
            left: NONE,
            right: NONE,
            parent: NONE,
            height: 1,
            flags: 0,
            reserved: 0,
            finish: f64::INFINITY,
            lease: f64::INFINITY,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Keys {
    pub finish: f64,
    pub lease: Option<f64>,
}

pub(super) trait Slot {
    fn node(&self) -> &Node;
    fn node_mut(&mut self) -> &mut Node;
    fn keys(&self) -> Keys;
}

#[derive(Clone, Copy)]
pub(super) enum Search {
    Finish,
    Lease,
}

fn height<S: Slot>(slots: &[S], handle: u32) -> u8 {
    if handle == NONE {
        0
    } else {
        slots[handle as usize].node().height
    }
}

fn refresh<S: Slot>(slots: &mut [S], handle: u32) {
    let keys = slots[handle as usize].keys();
    let node = *slots[handle as usize].node();
    // The original finish predicate is !(finish > threshold), so a NaN
    // finish must never let this subtree be skipped.
    let mut finish = if keys.finish.is_nan() {
        f64::NEG_INFINITY
    } else {
        keys.finish
    };
    let mut lease = keys.lease.unwrap_or(f64::INFINITY);
    let mut flags = u8::from(keys.lease.is_some()) * HAS_LEASE;
    for child in [node.left, node.right] {
        if child != NONE {
            let child = slots[child as usize].node();
            finish = finish.min(child.finish);
            if child.flags & HAS_LEASE != 0 {
                lease = lease.min(child.lease);
                flags |= HAS_LEASE;
            }
        }
    }
    let height = 1 + height(slots, node.left).max(height(slots, node.right));
    let node = slots[handle as usize].node_mut();
    node.finish = finish;
    node.lease = lease;
    node.flags = flags;
    node.height = height;
}

fn replace<S: Slot>(slots: &mut [S], root: &mut u32, old: u32, new: u32) {
    let parent = slots[old as usize].node().parent;
    if parent == NONE {
        *root = new;
    } else if slots[parent as usize].node().left == old {
        slots[parent as usize].node_mut().left = new;
    } else {
        debug_assert_eq!(slots[parent as usize].node().right, old);
        slots[parent as usize].node_mut().right = new;
    }
    if new != NONE {
        slots[new as usize].node_mut().parent = parent;
    }
}

fn rotate_left<S: Slot>(slots: &mut [S], root: &mut u32, handle: u32) -> u32 {
    let pivot = slots[handle as usize].node().right;
    let middle = slots[pivot as usize].node().left;
    replace(slots, root, handle, pivot);
    slots[pivot as usize].node_mut().left = handle;
    slots[handle as usize].node_mut().parent = pivot;
    slots[handle as usize].node_mut().right = middle;
    if middle != NONE {
        slots[middle as usize].node_mut().parent = handle;
    }
    refresh(slots, handle);
    refresh(slots, pivot);
    pivot
}

fn rotate_right<S: Slot>(slots: &mut [S], root: &mut u32, handle: u32) -> u32 {
    let pivot = slots[handle as usize].node().left;
    let middle = slots[pivot as usize].node().right;
    replace(slots, root, handle, pivot);
    slots[pivot as usize].node_mut().right = handle;
    slots[handle as usize].node_mut().parent = pivot;
    slots[handle as usize].node_mut().left = middle;
    if middle != NONE {
        slots[middle as usize].node_mut().parent = handle;
    }
    refresh(slots, handle);
    refresh(slots, pivot);
    pivot
}

fn balance<S: Slot>(slots: &mut [S], root: &mut u32, mut handle: u32) {
    while handle != NONE {
        refresh(slots, handle);
        let node = *slots[handle as usize].node();
        let difference = i16::from(height(slots, node.left)) - i16::from(height(slots, node.right));
        let top = if difference > 1 {
            let child = *slots[node.left as usize].node();
            if height(slots, child.left) < height(slots, child.right) {
                rotate_left(slots, root, node.left);
            }
            rotate_right(slots, root, handle)
        } else if difference < -1 {
            let child = *slots[node.right as usize].node();
            if height(slots, child.right) < height(slots, child.left) {
                rotate_right(slots, root, node.right);
            }
            rotate_left(slots, root, handle)
        } else {
            handle
        };
        handle = slots[top as usize].node().parent;
    }
}

/// Append after the old linked-list tail. No allocation or new failure point.
pub(super) fn append<S: Slot>(slots: &mut [S], root: &mut u32, handle: u32, tail: u32) {
    *slots[handle as usize].node_mut() = Node::default();
    slots[handle as usize].node_mut().parent = tail;
    refresh(slots, handle);
    if tail == NONE {
        debug_assert_eq!(*root, NONE);
        *root = handle;
    } else {
        debug_assert_eq!(slots[tail as usize].node().right, NONE);
        slots[tail as usize].node_mut().right = handle;
        balance(slots, root, tail);
    }
}

/// Remove a physical handle without moving any other flight record.
pub(super) fn remove<S: Slot>(slots: &mut [S], root: &mut u32, handle: u32) {
    let old = *slots[handle as usize].node();
    let start;
    if old.left == NONE || old.right == NONE {
        let child = if old.left == NONE {
            old.right
        } else {
            old.left
        };
        replace(slots, root, handle, child);
        start = old.parent;
    } else {
        let mut successor = old.right;
        while slots[successor as usize].node().left != NONE {
            successor = slots[successor as usize].node().left;
        }
        let successor_parent = slots[successor as usize].node().parent;
        if successor_parent == handle {
            start = successor;
        } else {
            let child = slots[successor as usize].node().right;
            replace(slots, root, successor, child);
            slots[successor as usize].node_mut().right = old.right;
            slots[old.right as usize].node_mut().parent = successor;
            start = successor_parent;
        }
        replace(slots, root, handle, successor);
        slots[successor as usize].node_mut().left = old.left;
        slots[old.left as usize].node_mut().parent = successor;
    }
    *slots[handle as usize].node_mut() = Node::default();
    balance(slots, root, start);
}

/// Only keys changed, so tree shape and insertion order stay fixed.
pub(super) fn changed<S: Slot>(slots: &mut [S], mut handle: u32) {
    while handle != NONE {
        refresh(slots, handle);
        handle = slots[handle as usize].node().parent;
    }
}

fn possible<S: Slot>(slots: &[S], handle: u32, threshold: f64, search: Search) -> bool {
    if handle == NONE {
        return false;
    }
    let node = slots[handle as usize].node();
    match search {
        Search::Finish => node.finish <= threshold,
        Search::Lease => node.flags & HAS_LEASE != 0 && node.lease <= threshold,
    }
}

fn matches<S: Slot>(slots: &[S], handle: u32, threshold: f64, search: Search) -> bool {
    let keys = slots[handle as usize].keys();
    match search {
        Search::Finish => !matches!(
            keys.finish.partial_cmp(&threshold),
            Some(std::cmp::Ordering::Greater)
        ),
        Search::Lease => keys.lease.is_some_and(|lease| lease <= threshold),
    }
}

fn first<S: Slot>(slots: &[S], mut handle: u32, threshold: f64, search: Search) -> Option<u32> {
    while possible(slots, handle, threshold, search) {
        let node = slots[handle as usize].node();
        if possible(slots, node.left, threshold, search) {
            handle = node.left;
        } else if matches(slots, handle, threshold, search) {
            return Some(handle);
        } else {
            handle = node.right;
        }
    }
    None
}

/// Find the same first record as a linked scan starting at `start`.
/// Callers retain the old scan for non-finite query thresholds.
pub(super) fn find<S: Slot>(
    slots: &[S],
    start: u32,
    threshold: f64,
    search: Search,
) -> Option<u32> {
    debug_assert!(threshold.is_finite());
    if start == NONE {
        return None;
    }
    if matches(slots, start, threshold, search) {
        return Some(start);
    }
    if let Some(found) = first(slots, slots[start as usize].node().right, threshold, search) {
        return Some(found);
    }
    let mut current = start;
    loop {
        let parent = slots[current as usize].node().parent;
        if parent == NONE {
            return None;
        }
        let node = slots[parent as usize].node();
        if node.left == current {
            // The ancestor precedes its right subtree in the linked order.
            if matches(slots, parent, threshold, search) {
                return Some(parent);
            }
            if let Some(found) = first(slots, node.right, threshold, search) {
                return Some(found);
            }
        }
        current = parent;
    }
}

#[cfg(test)]
#[path = "queue_flight_index_tests.rs"]
mod tests;
