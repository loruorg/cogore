//! Exact, immutable cost templates for the private alpha runtime.
use super::{
    compile_bulk::{BulkOperation, BulkPlan},
    compile_design::CompiledDesign,
    compile_resources::FixedTerm,
};
use crate::physical_timing::{RatioPs, TimingResult};
use cogore_content::{Ps, path::*};

// The order is also the explicit causal tie priority. No enum layout is hashed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Term {
    Queue,
    Serialization,
    Switching,
    Stack,
    Device,
    Setup,
    Propagation,
    Compute,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PathTimingTerms {
    pub values: [u64; 8],
}
impl PathTimingTerms {
    pub const ZERO: Self = Self { values: [0; 8] };
    pub fn get(self, term: Term) -> Ps {
        Ps::new(self.values[term as usize])
    }
    pub fn total(self) -> Result<Ps, PathError> {
        self.values
            .into_iter()
            .try_fold(0u64, |sum, value| {
                sum.checked_add(value)
                    .ok_or_else(|| error("The timing sum overflowed."))
            })
            .map(Ps::new)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Interval {
    pub term: Term,
    pub duration: RatioPs,
}

pub(super) fn error(message: &str) -> PathError {
    PathError::at("runtime", message)
}
pub(super) fn checked<T>(result: TimingResult<T>) -> Result<T, PathError> {
    result.map_err(|value| error(&value.to_string()))
}
pub(super) fn zero() -> RatioPs {
    RatioPs::integer(Ps::new(0))
}
fn fixed(term: FixedTerm) -> Term {
    match term {
        FixedTerm::Switching => Term::Switching,
        FixedTerm::Stack => Term::Stack,
        FixedTerm::Device => Term::Device,
    }
}
fn append(rows: &mut Vec<Interval>, term: Term, duration: RatioPs) {
    if duration.numerator() != 0 {
        rows.push(Interval { term, duration });
    }
}

pub(super) fn compile_costs(
    design: &CompiledDesign,
    plan: &BulkPlan,
) -> Result<Vec<Vec<Interval>>, PathError> {
    let mut result = Vec::with_capacity(plan.operations.len());
    for operation in &plan.operations {
        let mut rows = Vec::new();
        match operation {
            BulkOperation::Compute { duration, .. } => append(&mut rows, Term::Compute, *duration),
            BulkOperation::Barrier => {}
            BulkOperation::Transfer {
                route_index,
                bytes,
                alpha_ps,
                ..
            } => {
                let route = &plan.routes[usize::from(*route_index)];
                let authored = design
                    .resolved()
                    .routes
                    .iter()
                    .find(|row| row.id == route.id)
                    .ok_or_else(|| error("The bound route is missing."))?;
                for id in &authored.segments {
                    let segment = design
                        .resolved()
                        .segments
                        .iter()
                        .find(|row| match row {
                            PathSegment::Wire { id: value, .. }
                            | PathSegment::Bus { id: value, .. }
                            | PathSegment::Delay { id: value, .. } => value == id,
                        })
                        .ok_or_else(|| error("The bound segment is missing."))?;
                    let resource = match segment {
                        PathSegment::Wire { resource_id, .. }
                        | PathSegment::Bus { resource_id, .. } => Some(resource_id),
                        PathSegment::Delay { .. } => None,
                    };
                    if let Some(resource) = resource {
                        let row = &design.resources().resources[resource];
                        append(
                            &mut rows,
                            fixed(row.fixed_term),
                            RatioPs::integer(row.fixed_ps),
                        );
                        if alpha_ps.is_none() {
                            let rate = route
                                .resources
                                .iter()
                                .find(|(id, _)| id == resource)
                                .ok_or_else(|| error("The route service is missing."))?
                                .1;
                            append(
                                &mut rows,
                                Term::Serialization,
                                checked(rate.checked_mul(*bytes))?,
                            );
                        }
                    } else {
                        let row = &design.resources().delays[id];
                        append(
                            &mut rows,
                            fixed(row.fixed_term),
                            RatioPs::integer(row.fixed_ps),
                        );
                    }
                    if matches!(segment, PathSegment::Wire { .. }) {
                        let terms = &design.geometry().wires[id];
                        append(
                            &mut rows,
                            Term::Switching,
                            RatioPs::integer(terms.switching_ps),
                        );
                        append(
                            &mut rows,
                            Term::Propagation,
                            RatioPs::integer(terms.propagation_ps),
                        );
                    }
                }
                if let Some(alpha) = alpha_ps {
                    let unloaded = checked(route.unloaded.total())?;
                    let residual =
                        checked(RatioPs::integer(*alpha).checked_sub(RatioPs::integer(unloaded)))?;
                    append(&mut rows, Term::Setup, residual);
                    append(
                        &mut rows,
                        Term::Serialization,
                        checked(route.bottleneck_per_byte.checked_mul(*bytes))?,
                    );
                }
            }
        }
        let sum = rows
            .iter()
            .try_fold(zero(), |sum, row| checked(sum.checked_add(row.duration)))?;
        if sum != operation.duration() {
            return Err(error(
                "The cost intervals do not equal the compiled duration.",
            ));
        }
        result.push(rows);
    }
    Ok(result)
}

/// Append an observed prefix, with one ceiling at each absolute boundary.
pub(super) fn observe_cost(
    rows: &[Interval],
    start: RatioPs,
    observed: RatioPs,
    terms: &mut PathTimingTerms,
    last_term: &mut Option<Term>,
) -> Result<RatioPs, PathError> {
    let mut at = start;
    for row in rows {
        if checked(at.checked_cmp(observed))?.is_ge() {
            break;
        }
        let full_end = checked(at.checked_add(row.duration))?;
        let end = if checked(full_end.checked_cmp(observed))?.is_gt() {
            observed
        } else {
            full_end
        };
        let added = checked(end.ceil())?.get() - checked(at.ceil())?.get();
        let value = &mut terms.values[row.term as usize];
        *value = value
            .checked_add(added)
            .ok_or_else(|| error("An observed timing term overflowed."))?;
        if end != at {
            *last_term = Some(row.term);
        }
        at = end;
    }
    Ok(at)
}
