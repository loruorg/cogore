//! Private board binding for the named-job model. Source and catalog are trusted.
use cogore_content::{
    BoardSnapshot, Connection, Part, PartCatalog, PartSpec, Properties, PropertySpec,
    PropertyValue, canonicalize, is_valid_board_id, validate_coordinates,
    work_queue::{
        CompletionMode, ReservationMode, WorkQueueError, WorkQueueSelection, WorkQueueSettings,
        WorkQueueSpec,
    },
};
use std::collections::BTreeSet;

type Result<T> = std::result::Result<T, WorkQueueError>;
const SETTINGS: [&str; 8] = [
    "capacityJobs",
    "visibilityTimeoutMs",
    "maxAttempts",
    "retryDelayMs",
    "activeWorkers",
    "deadLetters",
    "reservationMode",
    "completionMode",
];

pub(super) struct CheckedWorkQueueDesign {
    source: WorkQueueSpec,
    board: BoardSnapshot,
    selection: WorkQueueSelection,
}
impl CheckedWorkQueueDesign {
    pub fn source(&self) -> &WorkQueueSpec {
        &self.source
    }
    pub fn board(&self) -> &BoardSnapshot {
        &self.board
    }
    pub fn selection(&self) -> &WorkQueueSelection {
        &self.selection
    }
}
fn error(path: impl Into<String>, message: &str) -> WorkQueueError {
    WorkQueueError {
        path: path.into(),
        message: message.into(),
    }
}
fn check(condition: bool, path: &str, message: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(error(path, message))
    }
}
fn part<'a>(board: &'a BoardSnapshot, id: &str) -> Result<&'a Part> {
    board
        .parts
        .iter()
        .find(|part| part.id == id)
        .ok_or_else(|| error("board.parts", "A required actor is missing."))
}
fn catalog_part<'a>(catalog: &'a PartCatalog, id: &str) -> Result<&'a PartSpec> {
    let spec = catalog
        .parts
        .get(id)
        .ok_or_else(|| error("catalog.parts", "A required part type is missing."))?;
    check(
        spec.id == id,
        "catalog.parts",
        "The part type ID does not match its key.",
    )?;
    Ok(spec)
}
fn bounds(board: &BoardSnapshot) -> Result<()> {
    check(
        board.parts.len() <= 10 && board.connections.len() <= 9 && board.zones.is_empty(),
        "board",
        "Use at most 10 parts and 9 links, with no zones.",
    )?;
    let mut ids = BTreeSet::new();
    for id in board
        .parts
        .iter()
        .map(|part| part.id.as_str())
        .chain(board.connections.iter().map(|link| link.id.as_str()))
    {
        check(
            is_valid_board_id(id) && ids.insert(id),
            "board.id",
            "Each part and link needs a distinct valid board ID.",
        )?;
    }
    Ok(())
}
fn roles(board: &BoardSnapshot, source: &WorkQueueSpec) -> Result<()> {
    let binding = &source.bindings;
    for actor in &board.parts {
        let kind = if actor.id == binding.producer_id.as_str() {
            "client.web"
        } else if actor.id == binding.queue_id.as_str() {
            "queue.work"
        } else if binding.worker_ids.iter().any(|id| id.as_str() == actor.id) {
            "svc.worker"
        } else {
            return Err(error("board.parts", "The board contains an unbound actor."));
        };
        check(
            actor.part_type == kind && actor.parent.is_none(),
            "board.parts",
            "Each actor needs its exact part type and no parent.",
        )?;
        validate_coordinates(&actor.props).map_err(|_| {
            error(
                "board.parts.props",
                "Use a valid latitude and longitude pair.",
            )
        })?;
    }
    part(board, binding.producer_id.as_str())?;
    part(board, binding.queue_id.as_str())?;
    Ok(())
}
#[derive(Clone, Copy)]
enum Setting<'a> {
    Number(f64),
    Bool(bool),
    Text(&'a str),
    Invalid,
}
impl<'a> Setting<'a> {
    fn property(value: &'a PropertyValue) -> Self {
        match value {
            PropertyValue::Number(value) => Self::Number(*value),
            PropertyValue::Bool(value) => Self::Bool(*value),
            PropertyValue::Text(value) => Self::Text(value),
            PropertyValue::TextList(_) => Self::Invalid,
        }
    }
    fn default(schema: &'a PropertySpec) -> Self {
        match schema {
            PropertySpec::Number { default, .. } => Self::Number(*default),
            PropertySpec::Boolean { default, .. } => Self::Bool(*default),
            PropertySpec::String { default, .. } => Self::Text(default),
            PropertySpec::List { .. } => Self::Invalid,
        }
    }
}
fn number(value: Setting<'_>, key: &str, lower: u64, upper: u64) -> Result<u64> {
    match value {
        Setting::Number(value)
            if value.is_finite()
                && !(value.is_sign_negative() && value == 0.0)
                && value.fract() == 0.0
                && value >= lower as f64
                && value <= upper as f64 =>
        {
            Ok(value as u64)
        }
        _ => Err(error(
            format!("board.queue.props.{key}"),
            "Use an exact unsigned integer within the setting bounds.",
        )),
    }
}
fn read_settings<'a>(get: impl Fn(&str) -> Setting<'a>) -> Result<WorkQueueSettings> {
    Ok(WorkQueueSettings {
        capacity_jobs: number(get("capacityJobs"), "capacityJobs", 1, 256)?,
        visibility_timeout_ms: number(
            get("visibilityTimeoutMs"),
            "visibilityTimeoutMs",
            1,
            60_000,
        )?,
        max_attempts: number(get("maxAttempts"), "maxAttempts", 1, 16)?,
        retry_delay_ms: number(get("retryDelayMs"), "retryDelayMs", 0, 60_000)?,
        active_workers: number(get("activeWorkers"), "activeWorkers", 1, 8)?,
        dead_letters: match get("deadLetters") {
            Setting::Bool(value) => value,
            _ => return Err(error("board.queue.props.deadLetters", "Use a boolean.")),
        },
        reservation_mode: match get("reservationMode") {
            Setting::Text("compareAndSet") => ReservationMode::CompareAndSet,
            Setting::Text("readThenWrite") => ReservationMode::ReadThenWrite,
            _ => {
                return Err(error(
                    "board.queue.props.reservationMode",
                    "Use an exact reservation mode.",
                ));
            }
        },
        completion_mode: match get("completionMode") {
            Setting::Text("receipt") => CompletionMode::Receipt,
            Setting::Text("jobId") => CompletionMode::JobId,
            _ => {
                return Err(error(
                    "board.queue.props.completionMode",
                    "Use an exact completion mode.",
                ));
            }
        },
    })
}
fn settings(actor: &Part, spec: &PartSpec) -> Result<WorkQueueSelection> {
    for key in spec.props.keys().chain(actor.props.keys()) {
        check(
            matches!(key.as_str(), "lat" | "lon") || SETTINGS.contains(&key.as_str()),
            "board.queue.props",
            "The queue permits only its eight settings and map coordinates.",
        )?;
    }
    for key in SETTINGS {
        check(
            spec.props.contains_key(key),
            "catalog.queue.props",
            "A queue setting default is missing.",
        )?;
    }
    // Check every default and selected scalar by reference before copying values.
    // A valid explicit setting cannot conceal an invalid catalog default.
    read_settings(|key| Setting::default(&spec.props[key]))
        .map_err(|e| error("catalog.queue.props", &e.message))?;
    let selected = read_settings(|key| {
        actor
            .props
            .get(key)
            .map_or_else(|| Setting::default(&spec.props[key]), Setting::property)
    })?;
    let mut props: Properties = SETTINGS
        .into_iter()
        .map(|key| (key.into(), spec.props[key].default_value()))
        .collect();
    spec.fill_and_validate(&mut props).map_err(|_| {
        error(
            "catalog.queue.props",
            "A queue default is outside its part schema.",
        )
    })?;
    for key in SETTINGS {
        if let Some(value) = actor.props.get(key) {
            props.insert(key.into(), value.clone());
        }
    }
    spec.fill_and_validate(&mut props).map_err(|_| {
        error(
            "board.queue.props",
            "A setting is outside the trusted part catalog.",
        )
    })?;
    Ok(WorkQueueSelection { settings: selected })
}
fn actor_defaults(actor: &Part, spec: &PartSpec, canonical: bool) -> Result<()> {
    let mut defaults: Properties = spec
        .props
        .iter()
        .filter(|(key, _)| !matches!(key.as_str(), "lat" | "lon"))
        .map(|(key, value)| (key.clone(), value.default_value()))
        .collect();
    if canonical {
        spec.fill_and_validate(&mut defaults)
            .map_err(|_| error("catalog.parts.props", "An actor default is invalid."))?;
    }
    for (key, value) in &actor.props {
        if matches!(key.as_str(), "lat" | "lon") {
            continue;
        }
        check(
            defaults.get(key) == Some(value),
            "board.parts.props",
            "Producer and worker settings must equal their catalog defaults.",
        )?;
    }
    Ok(())
}
fn defaults(board: &BoardSnapshot, catalog: &PartCatalog, canonical: bool) -> Result<()> {
    for actor in &board.parts {
        if actor.part_type != "queue.work" {
            actor_defaults(actor, catalog_part(catalog, &actor.part_type)?, canonical)?;
        }
    }
    Ok(())
}
fn topology(
    board: &BoardSnapshot,
    source: &WorkQueueSpec,
    selected: &WorkQueueSettings,
) -> Result<()> {
    let binding = &source.bindings;
    for worker in binding
        .worker_ids
        .iter()
        .take(selected.active_workers as usize)
    {
        part(board, worker.as_str())?;
    }
    let mut edges = BTreeSet::from([(
        binding.producer_id.as_str(),
        "out",
        binding.queue_id.as_str(),
        "in",
    )]);
    for worker in &binding.worker_ids {
        if board.parts.iter().any(|part| part.id == worker.as_str()) {
            edges.insert((binding.queue_id.as_str(), "out", worker.as_str(), "in"));
        }
    }
    for link in &board.connections {
        let default = Connection {
            id: link.id.clone(),
            from: link.from.clone(),
            to: link.to.clone(),
            ..Connection::default()
        };
        check(
            link == &default,
            "board.connections",
            "Use HTTP/2 links with all transport and physical settings at their defaults.",
        )?;
        check(
            edges.remove(&(
                link.from.node.as_str(),
                link.from.port.as_str(),
                link.to.node.as_str(),
                link.to.port.as_str(),
            )),
            "board.connections",
            "A link is extra, repeated, reversed or on the wrong port.",
        )?;
    }
    check(
        edges.is_empty(),
        "board.connections",
        "A required actor link is missing.",
    )
}

/// Only the host's trusted source and catalog may enter this private factory.
pub(super) fn compile_board(
    source: &WorkQueueSpec,
    board: &BoardSnapshot,
    catalog: &PartCatalog,
) -> Result<CheckedWorkQueueDesign> {
    bounds(board)?;
    source.validate()?;
    check(
        board.catalog_version == catalog.version,
        "board.catalogVersion",
        "The board catalog version does not match trusted content.",
    )?;
    roles(board, source)?;
    let queue = catalog_part(catalog, "queue.work")?;
    let selection = settings(part(board, source.bindings.queue_id.as_str())?, queue)?;
    source.select(&selection)?;
    defaults(board, catalog, false)?;
    topology(board, source, &selection.settings)?;
    let canonical =
        canonicalize(board, catalog).map_err(|e| error(format!("board.{}", e.path), &e.message))?;
    roles(&canonical, source)?;
    defaults(&canonical, catalog, true)?;
    topology(&canonical, source, &selection.settings)?;
    check(
        settings(part(&canonical, source.bindings.queue_id.as_str())?, queue)? == selection,
        "board.queue.props",
        "Board normalization changed the selected settings.",
    )?;
    Ok(CheckedWorkQueueDesign {
        source: source.clone(),
        board: canonical,
        selection,
    })
}
