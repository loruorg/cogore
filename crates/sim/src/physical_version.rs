//! Reject physical inputs until a simulator release implements their laws.
use crate::{SimError, SimInput};
use cogore_content::{AutoOrNumber, GeoMode};

pub(crate) fn check(input: &SimInput) -> Result<(), SimError> {
    let physical_link = std::iter::once(&input.board)
        .chain(std::iter::once(&input.level.given))
        .chain(input.checkpoints.iter().map(|checkpoint| &checkpoint.board))
        .flat_map(|board| &board.connections)
        .any(|link| {
            matches!(link.latency, AutoOrNumber::Auto(_))
                && (link.medium.is_some() || link.length_m.is_some())
        });
    if input.level.geo == Some(GeoMode::Distance) || physical_link {
        return Err(SimError::Unsupported(
            "Physical route timing needs a new simulator version".into(),
        ));
    }
    Ok(())
}
