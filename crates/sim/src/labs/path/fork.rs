//! Fallible storage copies for private command candidates.
use cogore_content::path::{PathError, PathId};
use std::collections::{BinaryHeap, VecDeque};

fn error() -> PathError {
    PathError::at("command", "Command storage is unavailable.")
}
#[cfg(test)]
thread_local! {
    static FAIL_AFTER: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}
#[cfg(test)]
#[allow(dead_code)]
pub(super) fn with_allocation_failure<T>(after: usize, operation: impl FnOnce() -> T) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            FAIL_AFTER.set(None);
        }
    }
    FAIL_AFTER.set(Some(after));
    let _reset = Reset;
    operation()
}
pub(super) fn before_allocation() -> Result<(), PathError> {
    #[cfg(test)]
    if FAIL_AFTER.with(|counter| match counter.get() {
        Some(0) => true,
        Some(value) => {
            counter.set(Some(value - 1));
            false
        }
        None => false,
    }) {
        return Err(error());
    }
    Ok(())
}
pub(super) fn vector<T>(capacity: usize) -> Result<Vec<T>, PathError> {
    before_allocation()?;
    let mut result = Vec::new();
    result.try_reserve_exact(capacity).map_err(|_| error())?;
    Ok(result)
}
pub(super) fn copy_vec<T: Copy>(source: &Vec<T>) -> Result<Vec<T>, PathError> {
    let mut result = vector(source.capacity())?;
    result.extend_from_slice(source);
    Ok(result)
}
pub(super) fn copy_heap<T: Copy + Ord>(source: &BinaryHeap<T>) -> Result<BinaryHeap<T>, PathError> {
    before_allocation()?;
    let mut result = BinaryHeap::new();
    result
        .try_reserve_exact(source.capacity())
        .map_err(|_| error())?;
    result.extend(source.iter().copied());
    Ok(result)
}
pub(super) fn copy_queue<T: Copy>(source: &VecDeque<T>) -> Result<VecDeque<T>, PathError> {
    before_allocation()?;
    let mut result = VecDeque::new();
    result
        .try_reserve_exact(source.capacity())
        .map_err(|_| error())?;
    result.extend(source.iter().copied());
    Ok(result)
}
pub(super) fn copy_id(source: &PathId) -> Result<PathId, PathError> {
    before_allocation()?;
    let mut result = String::new();
    result
        .try_reserve_exact(source.as_str().len())
        .map_err(|_| error())?;
    result.push_str(source.as_str());
    PathId::new(result).map_err(|_| error())
}
