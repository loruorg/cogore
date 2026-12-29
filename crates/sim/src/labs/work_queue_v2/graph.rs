use cogore_content::{
    BoardSnapshot, Connection, Part, PartCatalog, PartSpec, PortDirection, PropertySpec,
    PropertyValue, Protocol, canonicalize, is_valid_board_id, work_queue_v2::*,
};
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, WorkQueueError>;
fn error(path: impl Into<String>, message: impl Into<String>) -> WorkQueueError {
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

#[derive(Clone, Debug)]
pub struct CheckedWorkQueueDesignV2 {
    source: WorkQueueSpecV2,
    board: BoardSnapshot,
    selection: WorkQueueSelectionV2,
    pub(super) graph: CompiledWorkQueueGraphV2,
}
impl CheckedWorkQueueDesignV2 {
    pub fn source(&self) -> &WorkQueueSpecV2 {
        &self.source
    }
    pub fn board(&self) -> &BoardSnapshot {
        &self.board
    }
    pub fn selection(&self) -> &WorkQueueSelectionV2 {
        &self.selection
    }
}

#[derive(Clone, Debug)]
pub(super) struct CompiledWorkQueueGraphV2 {
    pub nodes: Vec<WorkQueueNodeSelectionV2>,
    pub routes: Vec<CompiledRouteV2>,
    pub by_id: BTreeMap<String, usize>,
    pub outputs: BTreeMap<(usize, WorkQueuePortV2), usize>,
    pub producer: usize,
    pub inbox: usize,
}
#[derive(Clone, Debug)]
pub(super) struct CompiledRouteV2 {
    pub source: usize,
    pub target: usize,
    pub selected: WorkQueueRouteV2,
}

fn numeric(value: &PropertyValue, key: &str, min: u64, max: u64) -> Result<u64> {
    match value {
        PropertyValue::Number(n)
            if n.is_finite()
                && !n.is_sign_negative()
                && n.fract() == 0.0
                && *n >= min as f64
                && *n <= max as f64 =>
        {
            Ok(*n as u64)
        }
        _ => Err(error(
            format!("board.props.{key}"),
            "Use an exact unsigned integer in range.",
        )),
    }
}
fn keys(role: WorkQueueActorRoleV2) -> &'static [&'static str] {
    match role {
        WorkQueueActorRoleV2::Inbox => &["capacityJobs", "maxAttempts"],
        WorkQueueActorRoleV2::Dispatcher => &["visibilityTimeoutMs"],
        WorkQueueActorRoleV2::Timer => &["retryDelayMs"],
        _ => &[],
    }
}
fn read_settings(
    role: WorkQueueActorRoleV2,
    get: impl Fn(&str) -> Result<PropertyValue>,
) -> Result<WorkQueueNodeSettingsV2> {
    use WorkQueueActorRoleV2 as R;
    Ok(match role {
        R::Producer => WorkQueueNodeSettingsV2::Producer,
        R::Worker => WorkQueueNodeSettingsV2::Worker,
        R::Store => WorkQueueNodeSettingsV2::Store,
        R::Inbox => WorkQueueNodeSettingsV2::Inbox(WorkQueueInboxSettingsV2 {
            capacity_jobs: numeric(&get("capacityJobs")?, "capacityJobs", 1, 256)?,
            max_attempts: numeric(&get("maxAttempts")?, "maxAttempts", 1, 16)?,
        }),
        R::Dispatcher => WorkQueueNodeSettingsV2::Dispatcher(WorkQueueDispatcherSettingsV2 {
            visibility_timeout_ms: numeric(
                &get("visibilityTimeoutMs")?,
                "visibilityTimeoutMs",
                1,
                60000,
            )?,
        }),
        R::Timer => WorkQueueNodeSettingsV2::Timer(WorkQueueTimerSettingsV2 {
            retry_delay_ms: numeric(&get("retryDelayMs")?, "retryDelayMs", 0, 60000)?,
        }),
    })
}
fn spec_for(catalog: &PartCatalog, role: WorkQueueActorRoleV2) -> Result<&PartSpec> {
    let spec = catalog
        .parts
        .get(role.catalog_id())
        .ok_or_else(|| error("catalog.parts", "A V2 part type is missing."))?;
    check(
        spec.id == role.catalog_id(),
        "catalog.parts",
        "A V2 part type has a different key.",
    )?;
    let expected: BTreeSet<_> = WorkQueuePortV2::ALL
        .into_iter()
        .filter(|port| port.output_for(role).is_some())
        .collect();
    let mut seen = BTreeSet::new();
    for port in &spec.ports {
        let id = WorkQueuePortV2::from_id(&port.id)
            .ok_or_else(|| error("catalog.ports", "A V2 port is unknown."))?;
        let output = id
            .output_for(role)
            .ok_or_else(|| error("catalog.ports", "The port does not belong to this role."))?;
        check(
            seen.insert(id)
                && port.protocols == [Protocol::Http2]
                && port.dir
                    == if output {
                        PortDirection::Out
                    } else {
                        PortDirection::In
                    }
                && (1..=64).contains(&port.max_links),
            "catalog.ports",
            "Use each declared V2 port once with its HTTP/2 direction and bound.",
        )?;
    }
    check(
        seen == expected,
        "catalog.ports",
        "A declared V2 port is missing.",
    )?;
    for key in spec.props.keys() {
        check(
            keys(role).contains(&key.as_str()) || matches!(key.as_str(), "lat" | "lon"),
            "catalog.props",
            "This role has no such setting.",
        )?;
    }
    for key in keys(role) {
        check(
            matches!(
                spec.props.get(*key),
                Some(PropertySpec::Number { integer: true, .. })
            ),
            "catalog.props",
            "Each role setting needs an integer catalog schema.",
        )?;
    }
    Ok(spec)
}
fn settings(
    source: &WorkQueueSpecV2,
    actor: &Part,
    role: WorkQueueActorRoleV2,
    spec: &PartSpec,
) -> Result<WorkQueueNodeSettingsV2> {
    for key in actor.props.keys() {
        check(
            keys(role).contains(&key.as_str()) || matches!(key.as_str(), "lat" | "lon"),
            "board.props",
            "This role has no such setting.",
        )?;
    }
    cogore_content::validate_coordinates(&actor.props)
        .map_err(|e| error("board.props", e.message))?;
    let defaults = read_settings(role, |key| {
        spec.props
            .get(key)
            .map(PropertySpec::default_value)
            .ok_or_else(|| error("catalog.props", "A default is missing."))
    })?;
    let authored = match role {
        WorkQueueActorRoleV2::Inbox => {
            WorkQueueNodeSettingsV2::Inbox(source.defaults.inbox.clone())
        }
        WorkQueueActorRoleV2::Dispatcher => {
            WorkQueueNodeSettingsV2::Dispatcher(source.defaults.dispatcher.clone())
        }
        WorkQueueActorRoleV2::Timer => {
            WorkQueueNodeSettingsV2::Timer(source.defaults.timer.clone())
        }
        _ => defaults.clone(),
    };
    check(
        defaults == authored,
        "source.defaults",
        "Role defaults must match the trusted catalog.",
    )?;
    let selected = read_settings(role, |key| {
        actor
            .props
            .get(key)
            .cloned()
            .or_else(|| spec.props.get(key).map(PropertySpec::default_value))
            .ok_or_else(|| error("board.props", "A setting is missing."))
    })?;
    source.check_node_settings(&selected)?;
    // Validate the catalog range even when the board overrides a bad default.
    let mut default_props = spec
        .props
        .iter()
        .filter(|(key, _)| !matches!(key.as_str(), "lat" | "lon"))
        .map(|(key, value)| (key.clone(), value.default_value()))
        .collect();
    spec.fill_and_validate(&mut default_props)
        .map_err(|e| error("catalog.props", e.message))?;
    let mut props = actor.props.clone();
    spec.fill_and_validate(&mut props)
        .map_err(|e| error("board.props", e.message))?;
    Ok(selected)
}

fn compile(
    source: &WorkQueueSpecV2,
    board: &BoardSnapshot,
    catalog: &PartCatalog,
) -> Result<(WorkQueueSelectionV2, CompiledWorkQueueGraphV2)> {
    check(
        board.parts.len() <= source.policy.max_parts as usize
            && board.connections.len() <= source.policy.max_links as usize
            && board.zones.is_empty(),
        "board",
        "The board exceeds the part or link bound, or has zones.",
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
            "Use distinct valid part and link IDs.",
        )?;
    }
    let mut nodes = Vec::with_capacity(board.parts.len());
    for actor in &board.parts {
        check(
            actor.parent.is_none(),
            "board.parts",
            "Queue actors cannot have a parent.",
        )?;
        let role = WorkQueueActorRoleV2::from_catalog_id(&actor.part_type)
            .ok_or_else(|| error("board.parts", "This is not a V2 queue actor."))?;
        let b = &source.bindings;
        let bound = if actor.id == b.producer_id.as_str() {
            Some(WorkQueueActorRoleV2::Producer)
        } else if actor.id == b.queue_id.as_str() {
            Some(WorkQueueActorRoleV2::Inbox)
        } else if b.worker_ids.iter().any(|id| id.as_str() == actor.id) {
            Some(WorkQueueActorRoleV2::Worker)
        } else {
            None
        };
        check(
            match bound {
                Some(expected) => role == expected,
                None => matches!(
                    role,
                    WorkQueueActorRoleV2::Dispatcher
                        | WorkQueueActorRoleV2::Store
                        | WorkQueueActorRoleV2::Timer
                ),
            },
            "board.parts",
            "Protected actors need their exact roles and IDs.",
        )?;
        let selected = settings(source, actor, role, spec_for(catalog, role)?)?;
        nodes.push(WorkQueueNodeSelectionV2 {
            id: WorkQueueId::new(&actor.id)?,
            settings: selected,
        });
    }
    nodes.sort_by(|a, b| a.id.cmp(&b.id));
    let by_id: BTreeMap<_, _> = nodes
        .iter()
        .enumerate()
        .map(|(i, node)| (node.id.as_str().to_owned(), i))
        .collect();
    for id in [&source.bindings.producer_id, &source.bindings.queue_id]
        .into_iter()
        .chain(&source.bindings.worker_ids)
    {
        check(
            by_id.contains_key(id.as_str()),
            "board.parts",
            "A protected actor is missing.",
        )?;
    }
    let mut routes = Vec::with_capacity(board.connections.len());
    let mut outputs = BTreeMap::new();
    let mut ordered: Vec<_> = board.connections.iter().collect();
    ordered.sort_by(|a, b| a.id.cmp(&b.id));
    for link in ordered {
        let default = Connection {
            id: link.id.clone(),
            from: link.from.clone(),
            to: link.to.clone(),
            cut: link.cut,
            ..Connection::default()
        };
        check(
            *link == default,
            "board.connections",
            "Use HTTP/2 links with default transport settings.",
        )?;
        let from = *by_id
            .get(&link.from.node)
            .ok_or_else(|| error("board.connections", "The source actor is missing."))?;
        let to = *by_id
            .get(&link.to.node)
            .ok_or_else(|| error("board.connections", "The destination actor is missing."))?;
        let from_port = WorkQueuePortV2::from_id(&link.from.port)
            .ok_or_else(|| error("board.connections", "The source port is unknown."))?;
        let to_port = WorkQueuePortV2::from_id(&link.to.port)
            .ok_or_else(|| error("board.connections", "The destination port is unknown."))?;
        let message = work_queue_route_kind_v2(
            nodes[from].settings.role(),
            from_port,
            nodes[to].settings.role(),
            to_port,
        )
        .ok_or_else(|| error("board.connections", "This edge cannot carry that message."))?;
        if link.cut {
            continue;
        }
        check(
            outputs.insert((from, from_port), routes.len()).is_none(),
            "board.connections",
            "An output port cannot have two active destinations.",
        )?;
        routes.push(CompiledRouteV2 {
            source: from,
            target: to,
            selected: WorkQueueRouteV2 {
                id: WorkQueueId::new(&link.id)?,
                from_actor_id: nodes[from].id.clone(),
                from_port,
                to_actor_id: nodes[to].id.clone(),
                to_port,
                message,
            },
        });
    }
    fn walk(
        node: usize,
        routes: &[CompiledRouteV2],
        path: &mut BTreeSet<usize>,
        depth: u8,
    ) -> Result<()> {
        check(
            depth <= MAX_WORK_QUEUE_V2_ROUTE_HOPS && path.insert(node),
            "board.connections",
            "The command graph has a cycle or exceeds its hop bound.",
        )?;
        for edge in routes.iter().filter(|edge| edge.source == node) {
            walk(edge.target, routes, path, depth + 1)?;
        }
        path.remove(&node);
        Ok(())
    }
    for i in 0..nodes.len() {
        walk(i, &routes, &mut BTreeSet::new(), 0)?;
    }
    let selection = WorkQueueSelectionV2 {
        nodes: nodes.clone(),
        routes: routes.iter().map(|route| route.selected.clone()).collect(),
    };
    selection.validate_wire()?;
    let graph = CompiledWorkQueueGraphV2 {
        producer: by_id[source.bindings.producer_id.as_str()],
        inbox: by_id[source.bindings.queue_id.as_str()],
        nodes,
        routes,
        by_id,
        outputs,
    };
    Ok((selection, graph))
}

/// Only a trusted source and catalog can create executable graph state.
pub fn check_work_queue_v2(
    source: &WorkQueueSpecV2,
    board: &BoardSnapshot,
    catalog: &PartCatalog,
) -> Result<CheckedWorkQueueDesignV2> {
    source.validate()?;
    check(
        board.parts.len() <= MAX_WORK_QUEUE_V2_PARTS
            && board.connections.len() <= MAX_WORK_QUEUE_V2_LINKS,
        "board",
        "The graph exceeds its hard bound.",
    )?;
    check(
        board.catalog_version == catalog.version,
        "board.catalogVersion",
        "The catalog version does not match trusted content.",
    )?;
    let (before, _) = compile(source, board, catalog)?;
    let canonical =
        canonicalize(board, catalog).map_err(|e| error(format!("board.{}", e.path), e.message))?;
    let (selection, graph) = compile(source, &canonical, catalog)?;
    check(
        before == selection,
        "board",
        "Normalization changed the graph or role settings.",
    )?;
    Ok(CheckedWorkQueueDesignV2 {
        source: source.clone(),
        board: canonical,
        selection,
        graph,
    })
}
