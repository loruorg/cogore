//! Round D1 cache-line law. The engine times one write to a line that the
//! core owns and one line move between cores. This law then runs every write
//! of every thread: a core runs one write at a time, a line serves one write
//! at a time, and a write to a line that another core wrote last moves the
//! line first. Two counters on one line make the cores take turns with a
//! move on each write (false sharing). All values are whole picoseconds.
use cogore_content::path::{CacheLineSpec, PathError, PathId};

fn error(message: &str) -> PathError {
    PathError::at("scenario.cacheLines", message)
}

/// The outcome of all writes of one layout.
#[derive(Clone, Debug, Default)]
pub(super) struct CacheLineOutcome {
    /// When the last write ends.
    pub end_ps: u64,
    /// (write time, count) for each distinct write time (wait included).
    pub latencies: Vec<(u64, u64)>,
    pub moves: u64,
    pub writes: u64,
}

struct Thread {
    core: usize,
    line: u64,
    left: u64,
    /// When the thread is ready for its next write.
    ready: u64,
}

pub(super) fn run(
    spec: &CacheLineSpec,
    layout_id: Option<&PathId>,
    hit_ps: u64,
    move_ps: u64,
) -> Result<CacheLineOutcome, PathError> {
    let layout = match layout_id {
        Some(id) => spec
            .layouts
            .iter()
            .find(|layout| &layout.id == id)
            .ok_or_else(|| error("The knob layout does not exist."))?,
        None => spec
            .layouts
            .first()
            .ok_or_else(|| error("The law has no layout."))?,
    };
    let mut cores: Vec<&PathId> = Vec::new();
    let mut threads = Vec::with_capacity(spec.writers.len());
    for writer in &spec.writers {
        let place = layout
            .placements
            .iter()
            .find(|row| row.writer == writer.id)
            .ok_or_else(|| error("The layout does not place a writer."))?;
        let node = place.node.as_ref().unwrap_or(&writer.node);
        let core = match cores.iter().position(|id| *id == node) {
            Some(at) => at,
            None => {
                cores.push(node);
                cores.len() - 1
            }
        };
        threads.push(Thread {
            core,
            line: place.offset_bytes / spec.line_bytes,
            left: writer.writes,
            ready: 0,
        });
    }
    let mut core_free = vec![0_u64; cores.len()];
    // (line, free time, last core): at most one row for each writer.
    let mut lines: Vec<(u64, u64, Option<usize>)> = Vec::new();
    for thread in &threads {
        if !lines.iter().any(|row| row.0 == thread.line) {
            lines.push((thread.line, 0, None));
        }
    }
    let line_at = |lines: &[(u64, u64, Option<usize>)], line: u64| {
        lines.iter().position(|row| row.0 == line).unwrap_or(0)
    };
    let mut out = CacheLineOutcome::default();
    loop {
        // The next write is the one that can start first. A line serves its
        // requests in arrival order: on a tie the thread that waits longest
        // goes first (then the lowest index).
        let mut next: Option<(u64, u64, usize)> = None;
        for (at, thread) in threads.iter().enumerate() {
            if thread.left == 0 {
                continue;
            }
            let start = thread
                .ready
                .max(core_free[thread.core])
                .max(lines[line_at(&lines, thread.line)].1);
            if next.is_none_or(|(best, ready, _)| (start, thread.ready) < (best, ready)) {
                next = Some((start, thread.ready, at));
            }
        }
        let Some((start, _, at)) = next else {
            break;
        };
        let thread = &mut threads[at];
        let row = line_at(&lines, thread.line);
        let moved = lines[row].2 != Some(thread.core);
        let cost = if moved { move_ps } else { hit_ps };
        let end = start
            .checked_add(cost)
            .ok_or_else(|| error("The write time overflowed."))?;
        let wait = end - thread.ready;
        match out.latencies.iter_mut().find(|row| row.0 == wait) {
            Some(row) => row.1 += 1,
            None => out.latencies.push((wait, 1)),
        }
        out.moves += u64::from(moved);
        out.writes += 1;
        out.end_ps = out.end_ps.max(end);
        lines[row] = (thread.line, end, Some(thread.core));
        core_free[thread.core] = end;
        thread.ready = end;
        thread.left -= 1;
    }
    Ok(out)
}

/// The p-th percentile (nearest rank) of a count histogram.
pub(super) fn quantile(counts: &[(u64, u64)], percent: u64) -> u64 {
    let mut counts = counts.to_vec();
    counts.sort_unstable();
    let total: u64 = counts.iter().map(|row| row.1).sum();
    if total == 0 {
        return 0;
    }
    let rank = (total * percent).div_ceil(100).max(1);
    let mut seen = 0;
    for (value, count) in counts {
        seen += count;
        if seen >= rank {
            return value;
        }
    }
    0
}
