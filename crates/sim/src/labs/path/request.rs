//! Private player fields. A trusted context remains required for every level run.
use super::input::{
    self, LevelRunRequest, PreparationTarget, PreparedPathRun, TrustedPathRunContext,
};
use super::scenario::RunVariant;
use crate::{SimOptions, VisualBudget};
use cogore_content::{
    BoardSnapshot,
    path::{MAX_PATH_INPUT_BYTES, PathError},
};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;

fn error(error: impl std::fmt::Display) -> PathError {
    PathError::at("request", error.to_string())
}
#[derive(Clone, Copy, Default)]
enum RawField<'a> {
    #[default]
    Missing,
    Present(&'a RawValue),
}
impl<'de: 'a, 'a> Deserialize<'de> for RawField<'a> {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        <&RawValue>::deserialize(decoder).map(Self::Present)
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request<'a> {
    #[serde(borrow)]
    board: &'a RawValue,
    #[serde(default, borrow)]
    seed: RawField<'a>,
    #[serde(default, borrow)]
    options: RawField<'a>,
    #[serde(default, borrow)]
    selection: RawField<'a>,
    /// Survive boards after build windows (round C1 scenarios only).
    #[serde(default, borrow)]
    checkpoints: RawField<'a>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCheckpoint<'a> {
    tick: u32,
    #[serde(borrow)]
    board: &'a RawValue,
}
#[derive(Deserialize)]
struct RawBoard<'a> {
    #[serde(default, borrow)]
    parts: Vec<RawPart<'a>>,
    #[serde(default, borrow, rename = "zones")]
    _zones: Vec<RawZone<'a>>,
}
#[derive(Deserialize)]
struct RawZone<'a> {
    #[serde(default, borrow, rename = "props")]
    _props: RawProperties<'a>,
}
#[derive(Deserialize)]
struct RawPart<'a> {
    #[serde(rename = "type")]
    part_type: String,
    #[serde(default, borrow)]
    props: RawProperties<'a>,
}
#[derive(Default)]
struct RawProperties<'a>(std::collections::BTreeMap<String, &'a RawValue>);
impl<'de: 'a, 'a> Deserialize<'de> for RawProperties<'a> {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        struct PropertiesVisitor;
        impl<'de> serde::de::Visitor<'de> for PropertiesVisitor {
            type Value = RawProperties<'de>;
            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("properties with unique keys")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut rows: A,
            ) -> Result<Self::Value, A::Error> {
                let mut values = std::collections::BTreeMap::new();
                while let Some((key, value)) = rows.next_entry::<String, &'de RawValue>()? {
                    if values.insert(key, value).is_some() {
                        return Err(serde::de::Error::custom(
                            "A board property key is repeated.",
                        ));
                    }
                }
                Ok(RawProperties(values))
            }
        }
        decoder.deserialize_map(PropertiesVisitor)
    }
}
pub(super) fn check_altitude_tokens<'map>(
    raw: &RawValue,
    property_key: impl Fn(&str) -> Result<Option<&'map str>, PathError>,
) -> Result<(), PathError> {
    let board: RawBoard<'_> = serde_json::from_slice(raw.get().as_bytes()).map_err(error)?;
    if board.parts.len() > 256 {
        return Err(error("The fixed Path board exceeds its part bound."));
    }
    for part in board.parts {
        if let Some(key) = property_key(&part.part_type)?
            && let Some(value) = part.props.0.get(key)
        {
            let altitude: u64 =
                cogore_content::path::decode_path_integer_json(value.get().as_bytes())?;
            if altitude > 1_000_000_000_000 {
                return Err(error("The board altitude exceeds its bound."));
            }
        }
    }
    Ok(())
}

// Keep the current option defaults and fields. Path uses a closed reader so an
// unsupported authority field cannot vanish in SimOptions' legacy open reader.
#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct Options {
    sandbox: bool,
    samples_per_class: u16,
    visual: bool,
    visual_budget: Budget,
    stop_on_fail: bool,
    timeline: bool,
    edits: Option<u32>,
    hint_tier: u8,
}
#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct Budget {
    per_connection_per_second: u16,
    global_per_second: u16,
}
impl Default for Options {
    fn default() -> Self {
        let SimOptions {
            sandbox,
            samples_per_class,
            visual,
            visual_budget,
            stop_on_fail,
            timeline,
            edits,
            hint_tier,
        } = SimOptions::default();
        Self {
            sandbox,
            samples_per_class,
            visual,
            visual_budget: Budget {
                per_connection_per_second: visual_budget.per_connection_per_second,
                global_per_second: visual_budget.global_per_second,
            },
            stop_on_fail,
            timeline,
            edits,
            hint_tier,
        }
    }
}
impl Default for Budget {
    fn default() -> Self {
        let VisualBudget {
            per_connection_per_second,
            global_per_second,
        } = VisualBudget::default();
        Self {
            per_connection_per_second,
            global_per_second,
        }
    }
}
impl From<Options> for SimOptions {
    fn from(value: Options) -> Self {
        let Options {
            sandbox,
            samples_per_class,
            visual,
            visual_budget,
            stop_on_fail,
            timeline,
            edits,
            hint_tier,
        } = value;
        Self {
            sandbox,
            samples_per_class,
            visual,
            visual_budget: VisualBudget {
                per_connection_per_second: visual_budget.per_connection_per_second,
                global_per_second: visual_budget.global_per_second,
            },
            stop_on_fail,
            timeline,
            edits,
            hint_tier,
        }
    }
}

pub(super) fn prepare_level_request(
    trusted: &TrustedPathRunContext,
    raw: &[u8],
    target: PreparationTarget<'_>,
) -> Result<PreparedPathRun, PathError> {
    prepare_request(trusted, raw, target, None, false, None)
}
pub(super) fn prepare_grade_request(
    trusted: &TrustedPathRunContext,
    raw: &[u8],
) -> Result<PreparedPathRun, PathError> {
    prepare_request(trusted, raw, PreparationTarget::FullRun, None, true, None)
}
/// One round C1 scenario run of a checked request (grade execution only).
pub(super) fn prepare_variant_request(
    trusted: &TrustedPathRunContext,
    raw: &[u8],
    variant: &RunVariant,
) -> Result<PreparedPathRun, PathError> {
    prepare_request(
        trusted,
        raw,
        PreparationTarget::FullRun,
        None,
        true,
        Some(variant),
    )
}
#[allow(dead_code, reason = "The loader uses the variant entry.")]
pub(super) fn prepare_puzzle_request(
    trusted: &TrustedPathRunContext,
    raw: &[u8],
    board: &BoardSnapshot,
) -> Result<PreparedPathRun, PathError> {
    prepare_puzzle_variant_request(trusted, raw, board, None)
}
pub(super) fn prepare_puzzle_variant_request(
    trusted: &TrustedPathRunContext,
    raw: &[u8],
    board: &BoardSnapshot,
    variant: Option<&RunVariant>,
) -> Result<PreparedPathRun, PathError> {
    let selection = trusted.puzzle_selection(board)?;
    let selected = serde_json::to_vec(&selection).map_err(error)?;
    let input = prepare_request(
        trusted,
        raw,
        PreparationTarget::FullRun,
        Some(&selected),
        false,
        variant,
    )?;
    let fixed = input::prepare_level_variant(
        trusted,
        LevelRunRequest {
            board,
            seed: None,
            options: SimOptions {
                hint_tier: input.level_input()?.options.hint_tier,
                ..SimOptions::default()
            },
        },
        &selected,
        PreparationTarget::FullRun,
        variant,
    )?;
    if !input.same_execution(&fixed) {
        return Err(error(
            "A puzzle needs its fixed board, seed, options and selection.",
        ));
    }
    Ok(input)
}
fn prepare_request(
    trusted: &TrustedPathRunContext,
    raw: &[u8],
    target: PreparationTarget<'_>,
    puzzle_selection: Option<&[u8]>,
    derive_selection: bool,
    variant: Option<&RunVariant>,
) -> Result<PreparedPathRun, PathError> {
    if raw.len() > MAX_PATH_INPUT_BYTES {
        return Err(error("The level request exceeds 2 MiB."));
    }
    let request: Request<'_> = serde_json::from_slice(raw).map_err(error)?;
    check_altitude_tokens(request.board, |part_type| {
        trusted.altitude_property_key(part_type)
    })?;
    // Board coordinates can be fractional. Do not pass the board to the integer reader.
    let board: BoardSnapshot =
        serde_json::from_slice(request.board.get().as_bytes()).map_err(error)?;
    let seed = match request.seed {
        RawField::Missing => None,
        RawField::Present(value) => Some(input::parse_seed(value.get().as_bytes())?),
    };
    let options = match request.options {
        RawField::Missing => SimOptions::default(),
        RawField::Present(value) => {
            cogore_content::path::decode_path_integer_json::<Options>(value.get().as_bytes())?
                .into()
        }
    };
    let mut checkpoints = Vec::new();
    if let RawField::Present(value) = request.checkpoints {
        let rows: Vec<RawCheckpoint<'_>> =
            serde_json::from_slice(value.get().as_bytes()).map_err(error)?;
        if rows.len() > 16 {
            return Err(error("A Survive run has at most 16 checkpoints."));
        }
        for row in rows {
            check_altitude_tokens(row.board, |part_type| {
                trusted.altitude_property_key(part_type)
            })?;
            checkpoints.push(cogore_content::BoardCheckpoint {
                tick: row.tick,
                board: serde_json::from_slice(row.board.get().as_bytes()).map_err(error)?,
            });
        }
    }
    let derived;
    let selection = match request.selection {
        RawField::Missing if derive_selection => {
            derived = serde_json::to_vec(&trusted.puzzle_selection(&board)?).map_err(error)?;
            derived.as_slice()
        }
        RawField::Missing => br#"{"controls":[]}"#.as_slice(),
        RawField::Present(value) => value.get().as_bytes(),
    };
    let selection = if let Some(fixed) = puzzle_selection {
        if let RawField::Present(_) = request.selection {
            let given = cogore_content::path::PathSelection::parse_json(selection)?;
            let expected = cogore_content::path::PathSelection::parse_json(fixed)?;
            if given != expected {
                return Err(error("A puzzle cannot replace its checked selection."));
            }
        }
        fixed
    } else {
        selection
    };
    input::prepare_level_checked(
        trusted,
        LevelRunRequest {
            board: &board,
            seed,
            options,
        },
        selection,
        target,
        variant,
        checkpoints,
    )
}
