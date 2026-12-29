//! Exact fluid caller ranges. Times are seconds; counts are requests and slots.
//! Resource owners report completed work. This state does not charge resources
//! or derive completion times from latency estimates. All storage is reserved
//! by `new`; a full pool returns an error before it changes accepted work.
//!
//! Callbacks use ordered prefixes of one homogeneous physical attempt. Split
//! an invocation before a partial retry or an out-of-order physical completion.
//! The adapter must split its resource queues at the same boundary. All required
//! branches join by source range, not by a sum of unrelated response counts.
//!
//! `advance_deadlines(t)` closes times strictly before t. `close_timestamp(t)`
//! closes t as well, after all physical receipts at t. A response at the deadline
//! therefore wins in either order relative to `advance_deadlines`. A callback
//! after its timestamp is closed is an error. No pending deadline survives the
//! final `close_timestamp` at the run horizon.
use std::mem::size_of;

const NONE: u32 = u32::MAX;
const MAX_COUNT: f64 = 9_007_199_254_740_991.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallerError {
    InvalidInput,
    Capacity,
    CallerFull,
    StaleHandle,
    ClosedTimestamp,
    DeadlinePending,
    ReceiptReuse,
    StaleReceipt,
    WrongResource,
    OutOfOrder,
    IncompleteWork,
    NeedsSplit,
    RetryExhausted,
    NotMergeable,
}
impl std::fmt::Display for CallerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "caller state: {self:?}")
    }
}
impl std::error::Error for CallerError {}
type Result<T> = std::result::Result<T, CallerError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvocationHandle(u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BranchHandle(u64);
fn before_time(a: f64, b: f64) -> bool {
    a < b && b - a > 8.0 * f64::EPSILON * a.abs().max(b.abs()).max(1.0)
}
fn index(handle: u64) -> usize {
    handle as u32 as usize
}
fn handle(index: usize, generation: u32) -> u64 {
    ((generation as u64) << 32) | index as u64
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Span {
    pub from: f64,
    pub to: f64,
}
impl Span {
    pub fn count(self) -> f64 {
        self.to - self.from
    }
    fn valid(self) -> bool {
        self.from.is_finite()
            && self.to.is_finite()
            && self.from >= 0.0
            && self.to > self.from
            && self.to <= MAX_COUNT
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct CallerCapacity {
    pub invocations: usize,
    pub branches: usize,
    pub response_segments: usize,
    pub resources: usize,
}
#[derive(Clone, Copy, Debug)]
pub struct InvocationSpec {
    pub owner: u16,
    pub class: u8,
    pub span: Span,
    pub at: f64,
    pub deadline: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BranchPlan {
    pub target: u16,
    pub request_resource: u16,
    pub service_resource: u16,
    pub response_resource: u16,
    pub cancellable: bool,
    pub durable_handoff: bool,
    /// Includes the first attempt. The adapter chooses whether to retry.
    pub max_attempts: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub resource: u16,
    pub serial: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Response {
    Success,
    Failure,
    RetryableFailure,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    pub observed: f64,
    pub released: f64,
    pub succeeded: f64,
    pub failed: f64,
    pub duplicate: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InvocationStatus {
    pub accepted: f64,
    pub pending: f64,
    pub succeeded: f64,
    pub failed: f64,
    pub timed_out: f64,
    pub cancelled: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timeout {
    pub invocation: InvocationHandle,
    pub owner: u16,
    pub class: u8,
    pub span: Span,
    pub at: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BranchProgress {
    pub span: Span,
    pub request_prefix: f64,
    pub service_prefix: f64,
    pub durable_prefix: f64,
    pub response_prefix: f64,
    pub joined_prefix: f64,
    pub attempt: u16,
    pub cancelled: bool,
}
#[derive(Clone, Copy, Debug, Default)]
struct Owner {
    limit: f64,
    active: f64,
}
#[derive(Clone, Copy, Debug)]
struct Cohort {
    spec: InvocationSpec,
    released: f64,
    succeeded: f64,
    failed: f64,
    timed_out: f64,
    cancelled: f64,
    first: u32,
    root: u32,
    count: u16,
    heap: u32,
    cancel_requested: bool,
}
impl Default for Cohort {
    fn default() -> Self {
        Self {
            spec: InvocationSpec {
                owner: 0,
                class: 0,
                span: Span::default(),
                at: 0.0,
                deadline: 0.0,
            },
            released: 0.0,
            succeeded: 0.0,
            failed: 0.0,
            timed_out: 0.0,
            cancelled: 0.0,
            first: NONE,
            root: NONE,
            count: 0,
            heap: NONE,
            cancel_requested: false,
        }
    }
}
#[derive(Clone, Copy, Debug)]
struct Branch {
    cohort: u32,
    next: u32,
    left: u32,
    right: u32,
    parent: u32,
    minimum: f64,
    plan: BranchPlan,
    start: f64,
    end: f64,
    request: f64,
    service: f64,
    durable: f64,
    response: f64,
    joined: f64,
    head: u32,
    tail: u32,
    attempt: u16,
    retry_wait: bool,
    cancelled: bool,
}
impl Default for Branch {
    fn default() -> Self {
        Self {
            cohort: NONE,
            next: NONE,
            left: NONE,
            right: NONE,
            parent: NONE,
            minimum: 0.0,
            plan: BranchPlan::default(),
            start: 0.0,
            end: 0.0,
            request: 0.0,
            service: 0.0,
            durable: 0.0,
            response: 0.0,
            joined: 0.0,
            head: NONE,
            tail: NONE,
            attempt: 1,
            retry_wait: false,
            cancelled: false,
        }
    }
}
#[derive(Clone, Copy, Debug)]
struct Segment {
    from: f64,
    to: f64,
    at: f64,
    success: bool,
    next: u32,
}
impl Default for Segment {
    fn default() -> Self {
        Self {
            from: 0.0,
            to: 0.0,
            at: 0.0,
            success: false,
            next: NONE,
        }
    }
}
#[derive(Clone, Copy, Debug)]
struct Slot<T> {
    value: T,
    generation: u32,
    next: u32,
    active: bool,
}
#[derive(Clone, Debug)]
struct Pool<T> {
    slots: Vec<Slot<T>>,
    free: u32,
    available: usize,
    used: usize,
    peak: usize,
}
impl<T: Copy + Default> Pool<T> {
    fn new(capacity: usize) -> Self {
        Self {
            slots: (0..capacity)
                .map(|i| Slot {
                    value: T::default(),
                    generation: 1,
                    next: if i + 1 < capacity {
                        (i + 1) as u32
                    } else {
                        NONE
                    },
                    active: false,
                })
                .collect(),
            free: if capacity == 0 { NONE } else { 0 },
            available: capacity,
            used: 0,
            peak: 0,
        }
    }
    fn insert(&mut self, value: T) -> Result<u32> {
        if self.free == NONE {
            return Err(CallerError::Capacity);
        }
        let i = self.free as usize;
        self.free = self.slots[i].next;
        self.slots[i].value = value;
        self.slots[i].active = true;
        self.available -= 1;
        self.used += 1;
        self.peak = self.peak.max(self.used);
        Ok(i as u32)
    }
    fn get(&self, h: u64) -> Result<T> {
        let slot = self.slots.get(index(h)).ok_or(CallerError::StaleHandle)?;
        if !slot.active || slot.generation != (h >> 32) as u32 {
            return Err(CallerError::StaleHandle);
        }
        Ok(slot.value)
    }
    fn h(&self, i: u32) -> u64 {
        handle(i as usize, self.slots[i as usize].generation)
    }
    fn remove(&mut self, i: u32) {
        let slot = &mut self.slots[i as usize];
        slot.active = false;
        self.used -= 1;
        // A generation is never reused, including after a retry.
        if let Some(generation) = slot.generation.checked_add(1) {
            slot.generation = generation;
            slot.next = self.free;
            self.free = i;
            self.available += 1;
        }
    }
    fn bytes(&self) -> usize {
        self.slots.capacity() * size_of::<Slot<T>>()
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Fingerprint {
    branch: u64,
    from: f64,
    to: f64,
    at: f64,
    stage: u8,
}
#[derive(Clone, Copy, Debug, Default)]
struct LastReceipt {
    serial: u64,
    fingerprint: Fingerprint,
    present: bool,
}

#[derive(Debug)]
pub struct CallerState {
    owners: Vec<Owner>,
    cohorts: Pool<Cohort>,
    branches: Pool<Branch>,
    segments: Pool<Segment>,
    receipts: Vec<LastReceipt>,
    heap: Vec<u32>,
    scratch: Vec<u32>,
    closed: f64,
    latest: f64,
    heap_peak: usize,
}
impl CallerState {
    pub fn new(capacity: CallerCapacity, caller_slots: &[f64]) -> Result<Self> {
        if capacity.invocations > 32_768
            || capacity.branches > 65_536
            || capacity.response_segments > 131_072
            || capacity.resources > 3_500
            || caller_slots.len() > 500
            || caller_slots
                .iter()
                .any(|n| !n.is_finite() || *n < 0.0 || *n > MAX_COUNT)
        {
            return Err(CallerError::InvalidInput);
        }
        Ok(Self {
            owners: caller_slots
                .iter()
                .map(|limit| Owner {
                    limit: *limit,
                    active: 0.0,
                })
                .collect(),
            cohorts: Pool::new(capacity.invocations),
            branches: Pool::new(capacity.branches),
            segments: Pool::new(capacity.response_segments),
            receipts: vec![LastReceipt::default(); capacity.resources],
            heap: Vec::with_capacity(capacity.invocations),
            scratch: Vec::with_capacity(capacity.branches.min(1500)),
            closed: f64::NEG_INFINITY,
            latest: f64::NEG_INFINITY,
            heap_peak: 0,
        })
    }
    /// Includes vector payload capacity, pool free links, join fields, heap
    /// positions, receipt fingerprints, scratch, and this object's headers.
    /// Allocator overhead and the engine's other state require an external test.
    pub fn memory_bytes(&self) -> usize {
        size_of::<Self>()
            + self.owners.capacity() * size_of::<Owner>()
            + self.cohorts.bytes()
            + self.branches.bytes()
            + self.segments.bytes()
            + self.receipts.capacity() * size_of::<LastReceipt>()
            + (self.heap.capacity() + self.scratch.capacity()) * size_of::<u32>()
    }
    pub fn active_slots(&self, owner: u16) -> Option<f64> {
        self.owners.get(owner as usize).map(|o| o.active)
    }
    pub fn set_slot_limit(&mut self, owner: u16, limit: f64) -> Result<()> {
        if !limit.is_finite() || !(0.0..=MAX_COUNT).contains(&limit) {
            return Err(CallerError::InvalidInput);
        }
        self.owners
            .get_mut(owner as usize)
            .ok_or(CallerError::InvalidInput)?
            .limit = limit;
        // Existing calls retain their slots when a checkpoint lowers capacity.
        Ok(())
    }
    pub fn status(&self, invocation: InvocationHandle) -> Result<InvocationStatus> {
        let c = self.cohorts.get(invocation.0)?;
        Ok(InvocationStatus {
            accepted: c.spec.span.count(),
            pending: c.spec.span.to - c.released,
            succeeded: c.succeeded,
            failed: c.failed,
            timed_out: c.timed_out,
            cancelled: c.cancelled,
        })
    }
    pub fn branch(&self, invocation: InvocationHandle, ordinal: usize) -> Result<BranchHandle> {
        let c = self.cohorts.get(invocation.0)?;
        if ordinal >= c.count as usize {
            return Err(CallerError::InvalidInput);
        }
        let mut i = c.first;
        for _ in 0..ordinal {
            i = self.b(i).next;
        }
        Ok(BranchHandle(self.branches.h(i)))
    }
    pub fn branch_progress(&self, branch: BranchHandle) -> Result<BranchProgress> {
        let b = self.branches.get(branch.0)?;
        Ok(BranchProgress {
            span: Span {
                from: b.start,
                to: b.end,
            },
            request_prefix: b.request,
            service_prefix: b.service,
            durable_prefix: b.durable,
            response_prefix: b.response,
            joined_prefix: b.joined,
            attempt: b.attempt,
            cancelled: b.cancelled,
        })
    }
    fn time(&self, at: f64) -> Result<()> {
        if !at.is_finite() || at < 0.0 {
            return Err(CallerError::InvalidInput);
        }
        if before_time(at, self.latest) || at <= self.closed {
            return Err(CallerError::ClosedTimestamp);
        }
        if self
            .heap
            .first()
            .is_some_and(|ci| before_time(self.c(*ci).spec.deadline, at))
        {
            return Err(CallerError::DeadlinePending);
        }
        Ok(())
    }
    fn plan(&self, plan: BranchPlan) -> Result<()> {
        if plan.target >= 500
            || plan.max_attempts == 0
            || plan.max_attempts > 101
            || [
                plan.request_resource,
                plan.service_resource,
                plan.response_resource,
            ]
            .iter()
            .any(|id| *id as usize >= self.receipts.len())
        {
            return Err(CallerError::InvalidInput);
        }
        Ok(())
    }
    pub fn admit(
        &mut self,
        spec: InvocationSpec,
        plans: &[BranchPlan],
    ) -> Result<InvocationHandle> {
        self.time(spec.at)?;
        if !spec.span.valid()
            || !spec.deadline.is_finite()
            || before_time(spec.deadline, spec.at)
            || spec.class >= 4
            || plans.is_empty()
            || plans.len() > 1500
        {
            return Err(CallerError::InvalidInput);
        }
        let owner = self
            .owners
            .get(spec.owner as usize)
            .ok_or(CallerError::InvalidInput)?;
        for plan in plans {
            self.plan(*plan)?;
        }
        let admitted = owner.active + spec.span.count();
        if admitted > owner.limit {
            return Err(CallerError::CallerFull);
        }
        if (admitted - owner.active - spec.span.count()).abs()
            > 8.0 * f64::EPSILON * spec.span.count().max(1.0)
        {
            return Err(CallerError::InvalidInput);
        }
        if self.cohorts.available == 0 || self.branches.available < plans.len() {
            return Err(CallerError::Capacity);
        }
        let ci = self.cohorts.insert(Cohort {
            spec,
            released: spec.span.from,
            count: plans.len() as u16,
            ..Cohort::default()
        })?;
        self.scratch.clear();
        for plan in plans {
            let start = spec.span.from;
            let bi = self.branches.insert(Branch {
                cohort: ci,
                plan: *plan,
                start,
                end: spec.span.to,
                request: start,
                service: start,
                durable: start,
                response: start,
                joined: start,
                minimum: start,
                ..Branch::default()
            })?;
            if let Some(previous) = self.scratch.last() {
                self.branches.slots[*previous as usize].value.next = bi;
            }
            self.scratch.push(bi);
        }
        let root = self.tree(0, self.scratch.len(), NONE);
        self.cohorts.slots[ci as usize].value.first = self.scratch[0];
        self.cohorts.slots[ci as usize].value.root = root;
        self.owners[spec.owner as usize].active += spec.span.count();
        self.heap_insert(ci);
        self.latest = self.latest.max(spec.at);
        Ok(InvocationHandle(self.cohorts.h(ci)))
    }
    fn b(&self, i: u32) -> Branch {
        self.branches.slots[i as usize].value
    }
    fn c(&self, i: u32) -> Cohort {
        self.cohorts.slots[i as usize].value
    }
    fn tree(&mut self, begin: usize, end: usize, parent: u32) -> u32 {
        if begin == end {
            return NONE;
        }
        let mid = (begin + end) / 2;
        let i = self.scratch[mid];
        let left = self.tree(begin, mid, i);
        let right = self.tree(mid + 1, end, i);
        let b = &mut self.branches.slots[i as usize].value;
        b.parent = parent;
        b.left = left;
        b.right = right;
        self.minimum(i);
        i
    }
    fn minimum(&mut self, i: u32) {
        let b = self.b(i);
        let mut minimum = b.joined;
        if b.left != NONE {
            minimum = minimum.min(self.b(b.left).minimum);
        }
        if b.right != NONE {
            minimum = minimum.min(self.b(b.right).minimum);
        }
        self.branches.slots[i as usize].value.minimum = minimum;
    }
    fn update_minimum(&mut self, mut i: u32) {
        while i != NONE {
            self.minimum(i);
            i = self.b(i).parent;
        }
    }
    fn receipt(
        &self,
        branch: BranchHandle,
        range: Span,
        at: f64,
        receipt: Receipt,
        stage: u8,
        resource: u16,
    ) -> Result<bool> {
        if receipt.resource != resource {
            return Err(CallerError::WrongResource);
        }
        self.time(at)?;
        let last = self
            .receipts
            .get(receipt.resource as usize)
            .ok_or(CallerError::WrongResource)?;
        let fingerprint = Fingerprint {
            branch: branch.0,
            from: range.from,
            to: range.to,
            at,
            stage,
        };
        if last.present {
            if receipt.serial < last.serial {
                return Err(CallerError::StaleReceipt);
            }
            if receipt.serial == last.serial {
                return if fingerprint == last.fingerprint {
                    Ok(false)
                } else {
                    Err(CallerError::ReceiptReuse)
                };
            }
        }
        Ok(true)
    }
    fn record(&mut self, branch: BranchHandle, range: Span, at: f64, receipt: Receipt, stage: u8) {
        self.receipts[receipt.resource as usize] = LastReceipt {
            serial: receipt.serial,
            fingerprint: Fingerprint {
                branch: branch.0,
                from: range.from,
                to: range.to,
                at,
                stage,
            },
            present: true,
        };
        self.latest = self.latest.max(at);
    }
    fn prefix(range: Span, prefix: f64, end: f64) -> Result<()> {
        if !range.valid() || range.from != prefix || range.to > end {
            return Err(CallerError::OutOfOrder);
        }
        Ok(())
    }
    pub fn request_delivered(
        &mut self,
        branch: BranchHandle,
        range: Span,
        at: f64,
        receipt: Receipt,
    ) -> Result<Progress> {
        self.work(branch, range, at, receipt, 0)
    }
    pub fn service_completed(
        &mut self,
        branch: BranchHandle,
        range: Span,
        at: f64,
        receipt: Receipt,
    ) -> Result<Progress> {
        self.work(branch, range, at, receipt, 1)
    }
    pub fn durable_admission(
        &mut self,
        branch: BranchHandle,
        range: Span,
        at: f64,
        receipt: Receipt,
    ) -> Result<Progress> {
        self.work(branch, range, at, receipt, 2)
    }
    fn work(
        &mut self,
        branch: BranchHandle,
        range: Span,
        at: f64,
        receipt: Receipt,
        stage: u8,
    ) -> Result<Progress> {
        let mut b = self.branches.get(branch.0)?;
        let resource = if stage == 0 {
            b.plan.request_resource
        } else {
            b.plan.service_resource
        };
        if !self.receipt(branch, range, at, receipt, stage, resource)? {
            return Ok(Progress {
                duplicate: true,
                ..Progress::default()
            });
        }
        if b.cancelled {
            return Err(CallerError::IncompleteWork);
        }
        if before_time(at, self.c(b.cohort).spec.at) {
            return Err(CallerError::OutOfOrder);
        }
        let prefix = match stage {
            0 => b.request,
            1 => b.service,
            _ => b.durable,
        };
        Self::prefix(range, prefix, b.end)?;
        if stage != 0 && range.to > b.request {
            return Err(CallerError::IncompleteWork);
        }
        if stage == 2 && !b.plan.durable_handoff {
            return Err(CallerError::InvalidInput);
        }
        match stage {
            0 => b.request = range.to,
            1 => b.service = range.to,
            _ => b.durable = range.to,
        }
        self.branches.slots[index(branch.0)].value = b;
        self.record(branch, range, at, receipt, stage);
        Ok(Progress {
            observed: range.count(),
            ..Progress::default()
        })
    }
    pub fn response_delivered(
        &mut self,
        branch: BranchHandle,
        range: Span,
        at: f64,
        outcome: Response,
        receipt: Receipt,
    ) -> Result<Progress> {
        let mut b = self.branches.get(branch.0)?;
        let stage = match outcome {
            Response::Success => 3,
            Response::Failure => 4,
            Response::RetryableFailure => 5,
        };
        if !self.receipt(branch, range, at, receipt, stage, b.plan.response_resource)? {
            return Ok(Progress {
                duplicate: true,
                ..Progress::default()
            });
        }
        Self::prefix(range, b.response, b.end)?;
        if outcome == Response::Success && range.to > b.request {
            return Err(CallerError::IncompleteWork);
        }
        if outcome == Response::Success
            && range.to
                > if b.plan.durable_handoff {
                    b.durable
                } else {
                    b.service
                }
        {
            return Err(CallerError::IncompleteWork);
        }
        let retry = outcome == Response::RetryableFailure && b.attempt < b.plan.max_attempts;
        if retry && range.to != b.end {
            return Err(CallerError::NeedsSplit);
        }
        if b.retry_wait || range.from != b.joined {
            return Err(CallerError::OutOfOrder);
        }
        let active = self.c(b.cohort).released < self.c(b.cohort).spec.span.to;
        if !retry
            && active
            && self.segments.available == 0
            && !self.can_extend_segment(b, at, outcome == Response::Success)
        {
            return Err(CallerError::Capacity);
        }
        b.response = range.to;
        if retry {
            b.retry_wait = true;
        } else {
            if active {
                self.append_segment(&mut b, range, at, outcome == Response::Success)?;
            }
            b.joined = range.to;
        }
        let bi = index(branch.0) as u32;
        self.branches.slots[bi as usize].value = b;
        self.record(branch, range, at, receipt, stage);
        self.update_minimum(bi);
        let mut progress = if active {
            self.join(b.cohort)?
        } else {
            Progress::default()
        };
        progress.observed = range.count();
        Ok(progress)
    }
    fn can_extend_segment(&self, b: Branch, at: f64, success: bool) -> bool {
        if b.tail == NONE {
            return false;
        }
        let tail = self.segments.slots[b.tail as usize].value;
        tail.to == b.joined && tail.at == at && tail.success == success
    }
    fn append_segment(&mut self, b: &mut Branch, span: Span, at: f64, success: bool) -> Result<()> {
        if self.can_extend_segment(*b, at, success) {
            self.segments.slots[b.tail as usize].value.to = span.to;
        } else {
            let i = self.segments.insert(Segment {
                from: span.from,
                to: span.to,
                at,
                success,
                next: NONE,
            })?;
            if b.tail == NONE {
                b.head = i;
            } else {
                self.segments.slots[b.tail as usize].value.next = i;
            }
            b.tail = i;
        }
        Ok(())
    }
    fn join(&mut self, ci: u32) -> Result<Progress> {
        let mut c = self.c(ci);
        let end = self.b(c.root).minimum;
        let mut result = Progress::default();
        while c.released < end {
            let mut next = end;
            let mut success = true;
            let mut bi = c.first;
            while bi != NONE {
                let b = self.b(bi);
                if b.head == NONE {
                    return Err(CallerError::IncompleteWork);
                }
                let segment = self.segments.slots[b.head as usize].value;
                if segment.from != c.released {
                    return Err(CallerError::OutOfOrder);
                }
                next = next.min(segment.to);
                success &= segment.success;
                bi = b.next;
            }
            let count = next - c.released;
            if success {
                c.succeeded += count;
                result.succeeded += count;
            } else {
                c.failed += count;
                result.failed += count;
            }
            result.released += count;
            c.released = next;
            bi = c.first;
            while bi != NONE {
                let mut b = self.b(bi);
                let si = b.head;
                let segment = self.segments.slots[si as usize].value;
                if segment.to == next {
                    b.head = segment.next;
                    if b.head == NONE {
                        b.tail = NONE;
                    }
                    self.segments.remove(si);
                } else {
                    self.segments.slots[si as usize].value.from = next;
                }
                self.branches.slots[bi as usize].value = b;
                bi = b.next;
            }
        }
        self.owners[c.spec.owner as usize].active -= result.released;
        self.cohorts.slots[ci as usize].value = c;
        if c.released == c.spec.span.to {
            self.heap_remove(ci);
        }
        Ok(result)
    }
    pub fn retry(
        &mut self,
        branch: BranchHandle,
        at: f64,
        plan: BranchPlan,
    ) -> Result<BranchHandle> {
        self.time(at)?;
        self.plan(plan)?;
        let mut b = self.branches.get(branch.0)?;
        let c = self.c(b.cohort);
        if !b.retry_wait
            || c.cancel_requested
            || c.released == c.spec.span.to
            || before_time(c.spec.deadline, at)
        {
            return Err(CallerError::IncompleteWork);
        }
        if b.attempt >= b.plan.max_attempts || plan.max_attempts != b.plan.max_attempts {
            return Err(CallerError::RetryExhausted);
        }
        let generation = self.branches.slots[index(branch.0)]
            .generation
            .checked_add(1)
            .ok_or(CallerError::Capacity)?;
        b.plan = plan;
        b.start = b.joined;
        b.request = b.joined;
        b.service = b.joined;
        b.durable = b.joined;
        b.response = b.joined;
        b.retry_wait = false;
        b.cancelled = false;
        b.attempt += 1;
        self.branches.slots[index(branch.0)].value = b;
        self.branches.slots[index(branch.0)].generation = generation;
        self.latest = self.latest.max(at);
        Ok(BranchHandle(self.branches.h(index(branch.0) as u32)))
    }
    pub fn request_cancel(&mut self, invocation: InvocationHandle, at: f64) -> Result<f64> {
        self.time(at)?;
        self.cohorts.get(invocation.0)?;
        let released = self.cancel(index(invocation.0) as u32, false);
        self.latest = self.latest.max(at);
        Ok(released)
    }
    fn cancel(&mut self, ci: u32, timed_out: bool) -> f64 {
        let mut c = self.c(ci);
        let count = c.spec.span.to - c.released;
        if timed_out {
            c.timed_out += count;
        } else {
            c.cancelled += count;
        }
        c.released = c.spec.span.to;
        c.cancel_requested = true;
        self.owners[c.spec.owner as usize].active -= count;
        self.cohorts.slots[ci as usize].value = c;
        self.heap_remove(ci);
        // Return-path segments already observed remain real work, but cannot
        // change the caller's outcome after timeout or cancellation.
        let mut bi = c.first;
        while bi != NONE {
            let mut b = self.b(bi);
            self.clear_segments(b.head);
            b.head = NONE;
            b.tail = NONE;
            self.branches.slots[bi as usize].value = b;
            bi = b.next;
        }
        count
    }
    pub fn cancel_delivered(
        &mut self,
        branch: BranchHandle,
        at: f64,
        receipt: Receipt,
    ) -> Result<Progress> {
        let mut b = self.branches.get(branch.0)?;
        let range = Span {
            from: b.start,
            to: b.end,
        };
        if !self.receipt(branch, range, at, receipt, 6, b.plan.service_resource)? {
            return Ok(Progress {
                duplicate: true,
                ..Progress::default()
            });
        }
        if !self.c(b.cohort).cancel_requested {
            return Err(CallerError::IncompleteWork);
        }
        let stopped = if b.plan.cancellable && !b.cancelled {
            b.end - b.service.max(b.durable)
        } else {
            0.0
        };
        if b.plan.cancellable {
            b.cancelled = true;
        }
        self.branches.slots[index(branch.0)].value = b;
        self.record(branch, range, at, receipt, 6);
        Ok(Progress {
            observed: stopped,
            ..Progress::default()
        })
    }
    pub fn advance_deadlines(&mut self, at: f64, expired: impl FnMut(Timeout)) -> Result<()> {
        self.close(at, false, expired)
    }
    pub fn close_timestamp(&mut self, at: f64, expired: impl FnMut(Timeout)) -> Result<()> {
        self.close(at, true, expired)
    }
    fn close(&mut self, at: f64, inclusive: bool, mut expired: impl FnMut(Timeout)) -> Result<()> {
        if !at.is_finite() || at < 0.0 || before_time(at, self.latest) || at < self.closed {
            return Err(CallerError::ClosedTimestamp);
        }
        let at = at.max(self.latest);
        while let Some(ci) = self.heap.first().copied() {
            let c = self.c(ci);
            if before_time(at, c.spec.deadline) || (!inclusive && !before_time(c.spec.deadline, at))
            {
                break;
            }
            let timeout = Timeout {
                invocation: InvocationHandle(self.cohorts.h(ci)),
                owner: c.spec.owner,
                class: c.spec.class,
                span: Span {
                    from: c.released,
                    to: c.spec.span.to,
                },
                at: c.spec.deadline,
            };
            self.cancel(ci, true);
            expired(timeout);
        }
        self.closed = self.closed.max(if inclusive {
            at
        } else {
            at - 8.0 * f64::EPSILON * at.abs().max(1.0)
        });
        self.latest = self.latest.max(at);
        Ok(())
    }
    fn earlier(&self, a: u32, b: u32) -> bool {
        let x = self.c(a).spec.deadline;
        let y = self.c(b).spec.deadline;
        x < y || (x == y && a < b)
    }
    fn heap_swap(&mut self, a: usize, b: usize) {
        self.heap.swap(a, b);
        self.cohorts.slots[self.heap[a] as usize].value.heap = a as u32;
        self.cohorts.slots[self.heap[b] as usize].value.heap = b as u32;
    }
    fn heap_up(&mut self, mut pos: usize) -> usize {
        while pos > 0 {
            let parent = (pos - 1) / 2;
            if !self.earlier(self.heap[pos], self.heap[parent]) {
                break;
            }
            self.heap_swap(pos, parent);
            pos = parent;
        }
        pos
    }
    fn heap_insert(&mut self, ci: u32) {
        let pos = self.heap.len();
        self.heap.push(ci);
        self.heap_peak = self.heap_peak.max(self.heap.len());
        self.cohorts.slots[ci as usize].value.heap = pos as u32;
        self.heap_up(pos);
    }
    fn heap_remove(&mut self, ci: u32) {
        let pos = self.c(ci).heap;
        if pos == NONE {
            return;
        }
        let pos = pos as usize;
        let last = self.heap.len() - 1;
        self.heap_swap(pos, last);
        self.heap.pop();
        self.cohorts.slots[ci as usize].value.heap = NONE;
        if pos >= self.heap.len() {
            return;
        }
        let mut pos = self.heap_up(pos);
        loop {
            let left = pos * 2 + 1;
            if left >= self.heap.len() {
                break;
            }
            let right = left + 1;
            let child =
                if right < self.heap.len() && self.earlier(self.heap[right], self.heap[left]) {
                    right
                } else {
                    left
                };
            if !self.earlier(self.heap[child], self.heap[pos]) {
                break;
            }
            self.heap_swap(pos, child);
            pos = child;
        }
    }
    fn clear_segments(&mut self, mut i: u32) {
        while i != NONE {
            let next = self.segments.slots[i as usize].value.next;
            self.segments.remove(i);
            i = next;
        }
    }
    pub fn retire(&mut self, invocation: InvocationHandle) -> Result<()> {
        let c = self.cohorts.get(invocation.0)?;
        if c.released != c.spec.span.to {
            return Err(CallerError::IncompleteWork);
        }
        let mut bi = c.first;
        while bi != NONE {
            let b = self.b(bi);
            if b.response < b.end && !(b.cancelled && b.response >= b.service.max(b.durable)) {
                return Err(CallerError::IncompleteWork);
            }
            bi = b.next;
        }
        bi = c.first;
        while bi != NONE {
            let b = self.b(bi);
            self.clear_segments(b.head);
            self.branches.remove(bi);
            bi = b.next;
        }
        self.heap_remove(index(invocation.0) as u32);
        self.cohorts.remove(index(invocation.0) as u32);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolUsage {
    pub capacity: usize,
    pub used: usize,
    pub peak: usize,
    pub bytes: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallerUsage {
    pub invocations: PoolUsage,
    pub branches: PoolUsage,
    pub response_segments: PoolUsage,
    pub resource_capacity: usize,
    pub heap_used: usize,
    pub heap_peak: usize,
    pub allocated_bytes: usize,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitResult {
    pub left: InvocationHandle,
    pub right: InvocationHandle,
    pub left_span: Span,
    pub right_span: Span,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitBranch {
    pub left: BranchHandle,
    pub right: BranchHandle,
    pub left_span: Span,
    pub right_span: Span,
}
pub struct SplitBranches<'a> {
    state: &'a CallerState,
    left: u32,
    right: u32,
}
impl Iterator for SplitBranches<'_> {
    type Item = SplitBranch;
    fn next(&mut self) -> Option<Self::Item> {
        if self.left == NONE || self.right == NONE {
            return None;
        }
        let left = self.state.b(self.left);
        let right = self.state.b(self.right);
        let item = SplitBranch {
            left: BranchHandle(self.state.branches.h(self.left)),
            right: BranchHandle(self.state.branches.h(self.right)),
            left_span: Span {
                from: left.start,
                to: left.end,
            },
            right_span: Span {
                from: right.start,
                to: right.end,
            },
        };
        self.left = left.next;
        self.right = right.next;
        Some(item)
    }
}
impl<T: Copy + Default> Pool<T> {
    fn usage(&self) -> PoolUsage {
        PoolUsage {
            capacity: self.slots.len(),
            used: self.used,
            peak: self.peak,
            bytes: self.bytes(),
        }
    }
}
impl Clone for CallerState {
    fn clone(&self) -> Self {
        // A checkpoint copy keeps spare capacity. Vec::clone alone would shrink
        // the empty heap/scratch and allocate again on a later physical tick.
        let mut heap = Vec::with_capacity(self.heap.capacity());
        heap.extend_from_slice(&self.heap);
        let mut scratch = Vec::with_capacity(self.scratch.capacity());
        scratch.extend_from_slice(&self.scratch);
        Self {
            owners: self.owners.clone(),
            cohorts: self.cohorts.clone(),
            branches: self.branches.clone(),
            segments: self.segments.clone(),
            receipts: self.receipts.clone(),
            heap,
            scratch,
            closed: self.closed,
            latest: self.latest,
            heap_peak: self.heap_peak,
        }
    }
}
impl CallerState {
    pub fn usage(&self) -> CallerUsage {
        CallerUsage {
            invocations: self.cohorts.usage(),
            branches: self.branches.usage(),
            response_segments: self.segments.usage(),
            resource_capacity: self.receipts.len(),
            heap_used: self.heap.len(),
            heap_peak: self.heap_peak,
            allocated_bytes: self.memory_bytes(),
        }
    }
    /// The adapter must atomically split its physical resource queues as well.
    /// Only unfinished source ranges can move to the right child. Completed
    /// caller outcomes stay on the left, so none are counted twice.
    pub fn split(&mut self, invocation: InvocationHandle, at_source: f64) -> Result<SplitResult> {
        let ci = index(invocation.0) as u32;
        let mut c = self.cohorts.get(invocation.0)?;
        if !at_source.is_finite()
            || at_source <= c.spec.span.from
            || at_source >= c.spec.span.to
            || at_source < c.released
            || c.cancel_requested
        {
            return Err(CallerError::InvalidInput);
        }
        let mut crossings = 0;
        let mut bi = c.first;
        while bi != NONE {
            let mut si = self.b(bi).head;
            while si != NONE {
                let segment = self.segments.slots[si as usize].value;
                if segment.from < at_source && segment.to > at_source {
                    crossings += 1;
                }
                si = segment.next;
            }
            bi = self.b(bi).next;
        }
        if self.cohorts.available == 0
            || self.branches.available < c.count as usize
            || self.segments.available < crossings
        {
            return Err(CallerError::Capacity);
        }
        let old_span = c.spec.span;
        let mut right = Cohort {
            spec: c.spec,
            released: at_source,
            count: c.count,
            ..Cohort::default()
        };
        right.spec.span.from = at_source;
        let ri = self.cohorts.insert(right)?;
        self.scratch.clear();
        bi = c.first;
        while bi != NONE {
            let old = self.b(bi);
            let mut left = old;
            let mut right = old;
            left.end = at_source;
            left.start = left.start.min(at_source);
            left.request = left.request.min(at_source);
            left.service = left.service.min(at_source);
            left.durable = left.durable.min(at_source);
            left.response = left.response.min(at_source);
            left.joined = left.joined.min(at_source);
            left.retry_wait &= left.joined < left.end;
            right.cohort = ri;
            right.next = NONE;
            right.left = NONE;
            right.right = NONE;
            right.parent = NONE;
            right.start = right.start.max(at_source);
            right.request = right.request.max(at_source);
            right.service = right.service.max(at_source);
            right.durable = right.durable.max(at_source);
            right.response = right.response.max(at_source);
            right.joined = right.joined.max(at_source);
            right.minimum = right.joined;
            right.retry_wait &= right.joined < right.end;
            left.head = NONE;
            left.tail = NONE;
            right.head = NONE;
            right.tail = NONE;
            let mut si = old.head;
            while si != NONE {
                let segment = self.segments.slots[si as usize].value;
                let next = segment.next;
                self.segments.slots[si as usize].value.next = NONE;
                if segment.to <= at_source {
                    self.attach(&mut left, si);
                } else if segment.from >= at_source {
                    self.attach(&mut right, si);
                } else {
                    self.segments.slots[si as usize].value.to = at_source;
                    self.attach(&mut left, si);
                    let new = self.segments.insert(Segment {
                        from: at_source,
                        next: NONE,
                        ..segment
                    })?;
                    self.attach(&mut right, new);
                }
                si = next;
            }
            self.branches.slots[bi as usize].value = left;
            self.update_minimum(bi);
            let new = self.branches.insert(right)?;
            if let Some(previous) = self.scratch.last() {
                self.branches.slots[*previous as usize].value.next = new;
            }
            self.scratch.push(new);
            bi = old.next;
        }
        let root = self.tree(0, self.scratch.len(), NONE);
        self.cohorts.slots[ri as usize].value.first = self.scratch[0];
        self.cohorts.slots[ri as usize].value.root = root;
        c.spec.span.to = at_source;
        self.cohorts.slots[ci as usize].value = c;
        if c.released == at_source {
            self.heap_remove(ci);
        }
        self.heap_insert(ri);
        Ok(SplitResult {
            left: invocation,
            right: InvocationHandle(self.cohorts.h(ri)),
            left_span: Span {
                from: old_span.from,
                to: at_source,
            },
            right_span: Span {
                from: at_source,
                to: old_span.to,
            },
        })
    }
    fn attach(&mut self, branch: &mut Branch, segment: u32) {
        if branch.tail == NONE {
            branch.head = segment;
        } else {
            self.segments.slots[branch.tail as usize].value.next = segment;
        }
        branch.tail = segment;
    }
    pub fn split_branches(&self, result: SplitResult) -> Result<SplitBranches<'_>> {
        let left = self.cohorts.get(result.left.0)?;
        let right = self.cohorts.get(result.right.0)?;
        if left.count != right.count
            || left.spec.span != result.left_span
            || right.spec.span != result.right_span
        {
            return Err(CallerError::InvalidInput);
        }
        Ok(SplitBranches {
            state: self,
            left: left.first,
            right: right.first,
        })
    }
    /// Merge only equal-time, unstarted, adjacent invocations with identical
    /// branch plans. Other physical phases need their exact separate records.
    pub fn merge_unstarted(
        &mut self,
        left: InvocationHandle,
        right: InvocationHandle,
    ) -> Result<InvocationHandle> {
        let li = index(left.0) as u32;
        let ri = index(right.0) as u32;
        let mut a = self.cohorts.get(left.0)?;
        let b = self.cohorts.get(right.0)?;
        if li == ri
            || a.spec.span.to != b.spec.span.from
            || a.spec.owner != b.spec.owner
            || a.spec.class != b.spec.class
            || a.spec.at != b.spec.at
            || a.spec.deadline != b.spec.deadline
            || a.count != b.count
            || a.cancel_requested
            || b.cancel_requested
            || a.released != a.spec.span.from
            || b.released != b.spec.span.from
        {
            return Err(CallerError::NotMergeable);
        }
        let mut ai = a.first;
        let mut bi = b.first;
        while ai != NONE {
            let x = self.b(ai);
            let y = self.b(bi);
            if x.plan != y.plan
                || [x.request, x.service, x.durable, x.response, x.joined]
                    .iter()
                    .any(|v| *v != x.start)
                || [y.request, y.service, y.durable, y.response, y.joined]
                    .iter()
                    .any(|v| *v != y.start)
                || x.attempt != 1
                || y.attempt != 1
                || x.cancelled
                || y.cancelled
                || x.head != NONE
                || y.head != NONE
            {
                return Err(CallerError::NotMergeable);
            }
            ai = x.next;
            bi = y.next;
        }
        ai = a.first;
        bi = b.first;
        while ai != NONE {
            let x = self.b(ai);
            let y = self.b(bi);
            self.branches.slots[ai as usize].value.end = b.spec.span.to;
            self.branches.remove(bi);
            ai = x.next;
            bi = y.next;
        }
        a.spec.span.to = b.spec.span.to;
        self.cohorts.slots[li as usize].value = a;
        self.heap_remove(ri);
        self.cohorts.remove(ri);
        Ok(left)
    }
}
