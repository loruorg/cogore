//! Exact ready-pair search, with the original nested scan as the test oracle.
//!
//! Sort positions by ready time, then merge the sorted lists of pair distances.
//! The first compatible distance has the same minimum as the nested scan.
//! All pairs at that distance are considered: rounded f64 differences can tie
//! even when the ready times differ. Original (a,b) positions break those ties.
//! Records
//! and times are never changed. The fixed workspace has no retained state.

pub(crate) const LIMIT: usize = 64;

#[derive(Clone, Copy, Debug)]
struct Candidate {
    delay: f64,
    left: u16,
    right: u16,
    a: u16,
    b: u16,
}
impl Candidate {
    const EMPTY: Self = Self {
        delay: 0.0,
        left: 0,
        right: 0,
        a: 0,
        b: 0,
    };
    fn before(self, other: Self) -> bool {
        self.delay < other.delay
            || self.delay == other.delay && (self.a, self.b) < (other.a, other.b)
    }
}

struct Workspace {
    times: [f64; LIMIT],
    order: [u16; LIMIT],
    heap: [Candidate; LIMIT],
    len: usize,
}
impl Workspace {
    fn candidate(&self, left: usize, right: usize) -> Candidate {
        let p = self.order[left];
        let q = self.order[right];
        let (a, b) = (p.min(q), p.max(q));
        Candidate {
            // Keep the original subtraction and abs, including their f64 bits.
            delay: (self.times[a as usize] - self.times[b as usize]).abs(),
            left: left as u16,
            right: right as u16,
            a,
            b,
        }
    }
    fn push(&mut self, value: Candidate) {
        let mut index = self.len;
        self.len += 1;
        while index > 0 {
            let parent = (index - 1) / 2;
            if !value.before(self.heap[parent]) {
                break;
            }
            self.heap[index] = self.heap[parent];
            index = parent;
        }
        self.heap[index] = value;
    }
    fn pop(&mut self) -> Option<Candidate> {
        if self.len == 0 {
            return None;
        }
        let result = self.heap[0];
        self.len -= 1;
        if self.len == 0 {
            return Some(result);
        }
        let value = self.heap[self.len];
        let mut index = 0;
        loop {
            let left = index * 2 + 1;
            if left >= self.len {
                break;
            }
            let right = left + 1;
            let child = if right < self.len && self.heap[right].before(self.heap[left]) {
                right
            } else {
                left
            };
            if !self.heap[child].before(value) {
                break;
            }
            self.heap[index] = self.heap[child];
            index = child;
        }
        self.heap[index] = value;
        Some(result)
    }
}

pub(crate) fn workspace_bytes() -> usize {
    std::mem::size_of::<Workspace>()
}

pub(crate) fn choose(
    count: usize,
    ready: impl Fn(usize) -> f64,
    compatible: impl Fn(usize, usize) -> bool,
) -> Option<(usize, usize, f64)> {
    debug_assert!(workspace_bytes() < 2 * 1024);
    assert!(
        count <= LIMIT,
        "ready merge uses the compiled 64-record bound"
    );
    if count < 2 {
        return None;
    }
    let mut workspace = Workspace {
        times: [0.0; LIMIT],
        order: [0; LIMIT],
        heap: [Candidate::EMPTY; LIMIT],
        len: 0,
    };
    for index in 0..count {
        workspace.times[index] = ready(index);
        workspace.order[index] = index as u16;
    }
    // Normal ready times are finite. Preserve the old result for any diagnostic
    // non-finite state instead of changing its comparison behavior.
    if workspace.times[..count]
        .iter()
        .any(|value| !value.is_finite())
    {
        let mut best = None;
        for a in 0..count {
            for b in a + 1..count {
                if compatible(a, b) {
                    let delay = (workspace.times[a] - workspace.times[b]).abs();
                    if best.is_none_or(|(_, _, old)| delay < old) {
                        best = Some((a, b, delay));
                    }
                }
            }
        }
        return best;
    }
    // The real queue bound is 64. A small stable insertion sort avoids a
    // separate generic sort body in WASM. Strict > keeps signed zeros and
    // equal times in their original position order.
    for right in 1..count {
        let value = workspace.order[right];
        let mut at = right;
        while at > 0
            && workspace.times[workspace.order[at - 1] as usize] > workspace.times[value as usize]
        {
            workspace.order[at] = workspace.order[at - 1];
            at -= 1;
        }
        workspace.order[at] = value;
    }
    for left in 0..count - 1 {
        workspace.push(workspace.candidate(left, left + 1));
    }
    let mut best: Option<(usize, usize, f64)> = None;
    while let Some(candidate) = workspace.pop() {
        if best.is_some_and(|(_, _, delay)| candidate.delay > delay) {
            break;
        }
        let a = candidate.a as usize;
        let b = candidate.b as usize;
        if best.is_none_or(|(old_a, old_b, _)| (a, b) < (old_a, old_b)) && compatible(a, b) {
            best = Some((a, b, candidate.delay));
            if (a, b) == (0, 1) {
                // No pair can precede this one in the original scan.
                break;
            }
        }
        let right = candidate.right as usize + 1;
        if right < count {
            workspace.push(workspace.candidate(candidate.left as usize, right));
        }
    }
    best
}
