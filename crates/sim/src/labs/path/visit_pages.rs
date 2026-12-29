//! Fixed visit slots. A command copies only the pages that it will change.
use super::super::fork;
use cogore_content::path::PathError;
use std::{
    alloc::{Layout, alloc, dealloc},
    ops::{Index, Range},
    ptr::NonNull,
    sync::atomic::{AtomicUsize, Ordering, fence},
};

// A burst step can change visits on many separate frames. Small pages keep the
// copied rows bounded even when those visit indexes are far apart.
const PAGE_ROWS: usize = 16;

// The control count and the fixed rows use one fallible allocation. A command
// must own a page alone before it can change a row.
struct Page<T: Copy> {
    owners: AtomicUsize,
    rows: [T; PAGE_ROWS],
}
struct SharedPage<T: Copy> {
    pointer: NonNull<Page<T>>,
}
impl<T: Copy> SharedPage<T> {
    fn new(rows: [T; PAGE_ROWS]) -> Result<Self, PathError> {
        fork::before_allocation()?;
        let layout = Layout::new::<Page<T>>();
        // SAFETY: The layout is nonzero because Page contains an AtomicUsize.
        // Null is checked before the exact Page value is written to the block.
        let pointer = NonNull::new(unsafe { alloc(layout) }.cast::<Page<T>>())
            .ok_or_else(|| PathError::at("command", "Command storage is unavailable."))?;
        unsafe {
            pointer.as_ptr().write(Page {
                owners: AtomicUsize::new(1),
                rows,
            });
        }
        Ok(Self { pointer })
    }
    fn page(&self) -> &Page<T> {
        // SAFETY: This handle holds one owner count, so the Page stays alive.
        unsafe { self.pointer.as_ref() }
    }
    fn is_unique(&self) -> bool {
        self.page().owners.load(Ordering::Acquire) == 1
    }
    fn set_unique(&mut self, index: usize, value: T) {
        assert!(
            self.is_unique(),
            "The event must prepare its visit page before commit."
        );
        // SAFETY: No other handle exists and this handle is borrowed mutably.
        // Shared row references cannot outlive an immutable borrow of this handle.
        unsafe {
            self.pointer.as_mut().rows[index] = value;
        }
    }
}
impl<T: Copy> Clone for SharedPage<T> {
    fn clone(&self) -> Self {
        let previous = self.page().owners.fetch_add(1, Ordering::Relaxed);
        // Match the standard shared-owner overflow guard. The number of Path
        // command handles is bounded well below this limit.
        if previous > isize::MAX as usize {
            std::process::abort();
        }
        Self {
            pointer: self.pointer,
        }
    }
}
impl<T: Copy> Drop for SharedPage<T> {
    fn drop(&mut self) {
        if self.page().owners.fetch_sub(1, Ordering::Release) == 1 {
            fence(Ordering::Acquire);
            // SAFETY: The last owner releases the exact allocation from new.
            // No reference to these rows can outlive its owning handle.
            unsafe {
                std::ptr::drop_in_place(self.pointer.as_ptr());
                dealloc(self.pointer.as_ptr().cast(), Layout::new::<Page<T>>());
            }
        }
    }
}
// SAFETY: Shared rows are immutable. A mutable row requires the sole owner.
// The bounds are the same as an atomic shared owner of T.
unsafe impl<T: Copy + Send + Sync> Send for SharedPage<T> {}
unsafe impl<T: Copy + Send + Sync> Sync for SharedPage<T> {}

pub(crate) struct VisitPages<T: Copy> {
    pages: Vec<SharedPage<T>>,
    len: usize,
}

impl<T: Copy> VisitPages<T> {
    pub(super) fn filled(len: usize, value: T) -> Result<Self, PathError> {
        let mut pages = fork::vector(len.div_ceil(PAGE_ROWS))?;
        for _ in (0..len).step_by(PAGE_ROWS) {
            pages.push(SharedPage::new([value; PAGE_ROWS])?);
        }
        Ok(Self { pages, len })
    }

    /// Add initialized spare rows. A failed allocation may leave spare pages,
    /// but it never changes the visible length or any existing row.
    pub(super) fn extend_filled(&mut self, len: usize, value: T) -> Result<(), PathError> {
        if len < self.len {
            return Err(PathError::at("runtime", "Page storage cannot shrink."));
        }
        let needed = len.div_ceil(PAGE_ROWS);
        if needed > self.pages.capacity() {
            fork::before_allocation()?;
            self.pages
                .try_reserve_exact(needed - self.pages.len())
                .map_err(|_| PathError::at("command", "Command storage is unavailable."))?;
        }
        while self.pages.len() < needed {
            self.pages.push(SharedPage::new([value; PAGE_ROWS])?);
        }
        self.len = len;
        Ok(())
    }

    pub(super) fn fork(&self) -> Result<Self, PathError> {
        let mut pages = fork::vector(self.pages.len())?;
        pages.extend(self.pages.iter().cloned());
        Ok(Self {
            pages,
            len: self.len,
        })
    }

    /// Finish every allocation before the event changes a value. Replacing a
    /// shared page with an equal private page does not change logical state.
    pub(super) fn prepare_write(&mut self, index: usize) -> Result<(), PathError> {
        if index >= self.len {
            return Err(PathError::at(
                "runtime",
                "The visit index is outside its plan.",
            ));
        }
        let page = &mut self.pages[index / PAGE_ROWS];
        if !page.is_unique() {
            *page = SharedPage::new(page.page().rows)?;
        }
        Ok(())
    }

    pub(super) fn set_prepared(&mut self, index: usize, value: T) {
        self.pages[index / PAGE_ROWS].set_unique(index % PAGE_ROWS, value);
    }

    pub(super) fn len(&self) -> usize {
        self.len
    }
    #[cfg_attr(
        test,
        allow(dead_code, reason = "Some source tests use only owned snapshots.")
    )]
    pub(super) fn get(&self, index: usize) -> Option<&T> {
        (index < self.len).then(|| &self[index])
    }
    pub(super) fn iter(&self) -> impl ExactSizeIterator<Item = &T> + DoubleEndedIterator {
        self.range(0..self.len)
    }
    pub(super) fn range(
        &self,
        range: Range<usize>,
    ) -> impl ExactSizeIterator<Item = &T> + DoubleEndedIterator {
        assert!(range.start <= range.end && range.end <= self.len);
        range.map(|index| &self[index])
    }

    #[cfg(test)]
    pub(super) fn storage_bytes(&self) -> (usize, usize) {
        let used = self.len * std::mem::size_of::<T>();
        let capacity = self.pages.len() * PAGE_ROWS * std::mem::size_of::<T>();
        (used, capacity)
    }

    #[cfg(test)]
    pub(super) fn shared_pages(&self, other: &Self) -> (usize, usize) {
        let shared = self
            .pages
            .iter()
            .zip(&other.pages)
            .filter(|(left, right)| left.pointer == right.pointer)
            .count();
        (shared, self.pages.len())
    }
}

impl<T: Copy> Index<usize> for VisitPages<T> {
    type Output = T;
    fn index(&self, index: usize) -> &Self::Output {
        assert!(index < self.len);
        &self.pages[index / PAGE_ROWS].page().rows[index % PAGE_ROWS]
    }
}
