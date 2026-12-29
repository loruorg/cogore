use crate::{BoardSnapshot, Properties, PropertyValue, ValidationError, ZoneType, canonical_float};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum MapProjection {
    Equirectangular,
}

/// View metadata only. Physical locations remain in part properties.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct BoardMap {
    pub projection: MapProjection,
}

pub fn validate_coordinates(props: &Properties) -> Result<(), ValidationError> {
    match (props.get("lat"), props.get("lon")) {
        (None, None) => Ok(()),
        (Some(PropertyValue::Number(lat)), Some(PropertyValue::Number(lon)))
            if lat.is_finite()
                && lon.is_finite()
                && (-90.0..=90.0).contains(lat)
                && (-180.0..=180.0).contains(lon) =>
        {
            Ok(())
        }
        _ => Err(ValidationError::at(
            "part.props",
            "Latitude and longitude need a finite, bounded pair",
        )),
    }
}

pub fn canonical_coordinates(props: &mut Properties) -> Result<(), ValidationError> {
    validate_coordinates(props)?;
    for name in ["lat", "lon"] {
        if let Some(PropertyValue::Number(value)) = props.get_mut(name) {
            *value = canonical_float(*value)?;
            if name == "lon" && *value == 180.0 {
                *value = -180.0;
            }
        }
    }
    Ok(())
}

/// Power is an overlay over racks. It is never a containment parent.
pub fn validate_placement(board: &BoardSnapshot) -> Result<(), ValidationError> {
    let power: BTreeSet<_> = board
        .zones
        .iter()
        .filter(|zone| zone.zone_type == ZoneType::Power)
        .map(|zone| zone.id.as_str())
        .collect();
    let racks: BTreeSet<_> = board
        .zones
        .iter()
        .filter(|zone| zone.zone_type == ZoneType::Rack)
        .map(|zone| zone.id.as_str())
        .collect();
    for parent in board
        .parts
        .iter()
        .filter_map(|part| part.parent.as_deref())
        .chain(board.zones.iter().filter_map(|zone| zone.parent.as_deref()))
    {
        if power.contains(parent) {
            return Err(ValidationError::at(
                parent,
                "A power overlay cannot contain parts or zones",
            ));
        }
    }
    for part in &board.parts {
        crate::link_physics::validate_region(&part.props)?;
        validate_coordinates(&part.props)?;
    }
    for zone in &board.zones {
        crate::link_physics::validate_region(&zone.props)?;
        match (zone.zone_type == ZoneType::Power, zone.props.get("feeds")) {
            (true, Some(PropertyValue::TextList(feeds))) => {
                let mut unique = BTreeSet::new();
                if feeds.is_empty()
                    || feeds.len() > 500
                    || feeds.iter().any(|id| {
                        !crate::is_valid_board_id(id)
                            || !racks.contains(id.as_str())
                            || !unique.insert(id)
                    })
                {
                    return Err(ValidationError::at(
                        &zone.id,
                        "Power feeds need 1 to 500 unique rack IDs",
                    ));
                }
            }
            (false, None) => {}
            _ => {
                return Err(ValidationError::at(
                    &zone.id,
                    "Only a power overlay has a rack feed list",
                ));
            }
        }
    }
    Ok(())
}
