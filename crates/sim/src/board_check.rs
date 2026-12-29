use cogore_content::{
    BehaviourKind, BoardSnapshot, LevelSpec, LevelType, Part, Properties, PropertyValue, ZoneType,
};

use crate::{
    BoardCheck, BoardIssue, IssueSeverity,
    report::{CostLine, LimitKind, LimitResult},
    resources::Resources,
};

fn locked_queue_anchor_matches(
    level: &LevelSpec,
    original: &Part,
    part: &Part,
    data: &Resources,
) -> bool {
    #[cfg(feature = "labs")]
    {
        crate::labs::work_queue_v2::locked_anchor_matches_v2(level, original, part, &data.catalog)
    }
    #[cfg(not(feature = "labs"))]
    {
        let _ = (level, original, part, data);
        false
    }
}

pub(crate) fn number(props: &Properties, key: &str, fallback: f64) -> f64 {
    props
        .get(key)
        .and_then(PropertyValue::number)
        .unwrap_or(fallback)
}
pub(crate) fn flag(props: &Properties, key: &str, fallback: bool) -> bool {
    props
        .get(key)
        .and_then(PropertyValue::boolean)
        .unwrap_or(fallback)
}
pub(crate) fn text<'a>(props: &'a Properties, key: &str, fallback: &'a str) -> &'a str {
    props
        .get(key)
        .and_then(PropertyValue::text)
        .unwrap_or(fallback)
}

pub(crate) fn host_index(board: &BoardSnapshot, part: &Part) -> Option<usize> {
    let mut parent = part.parent.as_deref();
    for _ in 0..board.zones.len() {
        let index = board
            .zones
            .iter()
            .position(|zone| Some(zone.id.as_str()) == parent)?;
        if board.zones[index].zone_type == ZoneType::Host {
            return Some(index);
        }
        parent = board.zones[index].parent.as_deref();
    }
    None
}

pub fn player_parts(level: &LevelSpec, board: &BoardSnapshot) -> u32 {
    player_parts_given(&level.given, board)
}
pub(crate) fn player_parts_given(given: &BoardSnapshot, board: &BoardSnapshot) -> u32 {
    board
        .parts
        .iter()
        .filter(|part| {
            !given
                .parts
                .iter()
                .any(|given| given.id == part.id && given.locked)
        })
        .count() as u32
}

/// The server computes a lower bound on edits from the final design.
pub(crate) fn edit_count(given: &BoardSnapshot, board: &BoardSnapshot) -> u32 {
    let mut edits = 0;
    for old in &given.parts {
        if let Some(new) = board.parts.iter().find(|part| part.id == old.id) {
            edits += u32::from(new.part_type != old.part_type);
            edits += u32::from(new.parent != old.parent);
            for key in old
                .props
                .keys()
                .chain(new.props.keys())
                .collect::<std::collections::BTreeSet<_>>()
            {
                edits += u32::from(new.props.get(key) != old.props.get(key));
            }
        } else {
            edits += 1;
        }
    }
    edits += board
        .parts
        .iter()
        .filter(|part| !given.parts.iter().any(|old| old.id == part.id))
        .count() as u32;
    for old in &given.connections {
        edits += u32::from(board.connections.iter().find(|link| link.id == old.id) != Some(old));
    }
    edits += board
        .connections
        .iter()
        .filter(|link| !given.connections.iter().any(|old| old.id == link.id))
        .count() as u32;
    for old in &given.zones {
        edits += u32::from(!board.zones.iter().any(|zone| {
            zone.id == old.id
                && zone.parent == old.parent
                && zone.zone_type == old.zone_type
                && zone.props == old.props
        }));
    }
    edits += board
        .zones
        .iter()
        .filter(|zone| !given.zones.iter().any(|old| old.id == zone.id))
        .count() as u32;
    edits
}

/// Links that break a level link lock. A board link matches the given link
/// with its ID, or else the given link between the same two parts. A matched
/// link keeps automatic values, has no lower latency and no higher bandwidth,
/// and keeps its medium and length. With `addedLinks`, a link with no match
/// keeps automatic values and no medium for each locked setting. Removing a
/// given link is not a lock change.
pub fn link_lock_violations(
    lock: &cogore_content::LinkLock,
    given: &BoardSnapshot,
    board: &BoardSnapshot,
) -> Vec<String> {
    use cogore_content::{AutoOrNumber, LinkLockProp};
    let locked = |prop| lock.props.contains(&prop);
    let mut changed = vec![];
    for link in &board.connections {
        let original = given
            .connections
            .iter()
            .find(|old| old.id == link.id)
            .or_else(|| {
                given
                    .connections
                    .iter()
                    .find(|old| old.from.node == link.from.node && old.to.node == link.to.node)
            });
        let valid = match original {
            Some(old) => {
                (!locked(LinkLockProp::Latency)
                    || match (&old.latency, &link.latency) {
                        (AutoOrNumber::Auto(_), AutoOrNumber::Auto(_)) => true,
                        (AutoOrNumber::Number(old), AutoOrNumber::Number(new)) => {
                            *new + 1e-9 >= *old
                        }
                        _ => false,
                    })
                    && (!locked(LinkLockProp::Bandwidth)
                        || match (&old.bandwidth, &link.bandwidth) {
                            (AutoOrNumber::Auto(_), AutoOrNumber::Auto(_)) => true,
                            (AutoOrNumber::Number(old), AutoOrNumber::Number(new)) => {
                                *new <= *old + 1e-9
                            }
                            _ => false,
                        })
                    && (!locked(LinkLockProp::Medium)
                        || (link.medium == old.medium && link.length_m == old.length_m))
            }
            None => {
                !lock.added_links
                    || ((!locked(LinkLockProp::Latency)
                        || matches!(link.latency, AutoOrNumber::Auto(_)))
                        && (!locked(LinkLockProp::Bandwidth)
                            || matches!(link.bandwidth, AutoOrNumber::Auto(_)))
                        && (!locked(LinkLockProp::Medium)
                            || (link.medium.is_none() && link.length_m.is_none())))
            }
        };
        if !valid {
            changed.push(link.id.clone());
        }
    }
    changed
}

/// IDs that level events name and the board does not have. A selector with
/// ":" (such as "type:svc.worker") never needs a part with that ID.
pub fn missing_event_targets(
    events: &[cogore_content::Event],
    board: &BoardSnapshot,
) -> Vec<String> {
    use cogore_content::Event;
    let part = |id: &str| id.contains(':') || board.parts.iter().any(|part| part.id == id);
    let zone = |id: &str| board.zones.iter().any(|zone| zone.id == id);
    let link = |id: &str| board.connections.iter().any(|link| link.id == id);
    let mut missing: Vec<String> = vec![];
    let mut need = |id: &str, found: bool| {
        if !found && !missing.iter().any(|old| old == id) {
            missing.push(id.into());
        }
    };
    for event in events {
        match event {
            Event::Delete { part: id, .. }
            | Event::DataLoss { part: id, .. }
            | Event::Slow { part: id, .. }
            | Event::GcPause { part: id, .. }
            | Event::ClockSkew { part: id, .. }
            | Event::Deploy { part: id, .. }
            | Event::ConfigChange { part: id, .. }
            | Event::Corrupt { part: id, .. }
            | Event::Compromise { part: id, .. } => need(id, part(id)),
            Event::Fail {
                part: id,
                zone: area,
                ..
            }
            | Event::Recover {
                part: id,
                zone: area,
                ..
            } => {
                if let Some(id) = id {
                    need(id, part(id));
                }
                if let Some(id) = area {
                    need(id, zone(id));
                }
            }
            Event::Partition { a, b, .. } => {
                need(a, part(a) || zone(a));
                need(b, part(b) || zone(b));
            }
            Event::Cut { connection, .. }
            | Event::Heal { connection, .. }
            | Event::LinkLatency { connection, .. }
            | Event::Loss { connection, .. } => need(connection, link(connection)),
            Event::NoisyNeighbor { host, .. } => need(host, zone(host)),
            Event::Spike { .. }
            | Event::HotKey { .. }
            | Event::RegionOutage { .. }
            | Event::PriceChange { .. } => {}
        }
    }
    missing
}
pub fn invoice(board: &BoardSnapshot, data: &Resources) -> Vec<CostLine> {
    invoice_for(board, data, &[], &[])
}
/// The bill with the extra price items that a level opts into. With no items
/// this is the old bill. Probe runs count the classes that have a probe.
pub fn invoice_for(
    board: &BoardSnapshot,
    data: &Resources,
    billed: &[String],
    classes: &[cogore_content::TrafficClass],
) -> Vec<CostLine> {
    let mut lines = invoice_base(board, data);
    if billed.is_empty() {
        return lines;
    }
    if billed.iter().any(|name| name == "gpu.servers") {
        // A GPU model server outside a host rents one GPU host per replica.
        for line in &mut lines {
            let Some(part) = board
                .parts
                .iter()
                .find(|part| line.part_id.as_deref() == Some(part.id.as_str()))
            else {
                continue;
            };
            let spec = &data.catalog.parts[&part.part_type];
            if spec.behaviour != BehaviourKind::GpuInfer || line.item != spec.price_item {
                continue;
            }
            let item = match text(&part.props, "gpuModel", "h100") {
                "l4" => "host.gpu.l4",
                _ => "host.gpu.h100",
            };
            let price = data.prices.items.get(item).map_or(0.0, |price| price.usd);
            line.item = item.into();
            line.quantity = number(&part.props, "replicas", 1.0);
            line.unit = "month".into();
            line.unit_cost_usd = price;
            line.cost_usd_month = line.quantity * price;
        }
    }
    for part in &board.parts {
        let Some(spec) = data.catalog.parts.get(&part.part_type) else {
            continue;
        };
        let replicas = number(&part.props, "replicas", 1.0);
        let (item, quantity, unit) = match spec.behaviour {
            BehaviourKind::Cache => (
                "memory.cache",
                number(&part.props, "sizeGb", 1.0) * replicas,
                "GB-month",
            ),
            BehaviourKind::Cdn => (
                "storage.cdn",
                number(&part.props, "sizeGb", 100.0) * replicas,
                "GB-month",
            ),
            BehaviourKind::Olap => (
                "storage.warehouse",
                number(&part.props, "diskGb", 10.0) * replicas,
                "GB-month",
            ),
            _ if part.part_type == "obs.synthetic" => {
                let links = board
                    .connections
                    .iter()
                    .filter(|link| link.from.node == part.id)
                    .count() as f64;
                let probed = classes
                    .iter()
                    .filter(|class| {
                        class
                            .monitoring
                            .as_ref()
                            .is_some_and(|monitoring| monitoring.probe.is_some())
                    })
                    .count() as f64;
                (
                    "probes.synthetic",
                    30.0 * 24.0 * 3600.0 / number(&part.props, "syntheticIntervalS", 60.0).max(1.0)
                        * links
                        * probed
                        / 1000.0,
                    "1000 probe runs",
                )
            }
            _ => continue,
        };
        if billed.iter().any(|name| name == item) {
            lines.push(crate::billing::line(
                &data.prices,
                item,
                &part.id,
                quantity,
                unit,
            ));
        }
    }
    lines.sort_by(|a, b| a.part_id.cmp(&b.part_id).then(a.item.cmp(&b.item)));
    lines
}
fn invoice_base(board: &BoardSnapshot, data: &Resources) -> Vec<CostLine> {
    let mut lines = Vec::with_capacity(board.parts.len() + board.zones.len());
    for zone in board
        .zones
        .iter()
        .filter(|zone| zone.zone_type == ZoneType::Host)
    {
        let item = text(&zone.props, "priceItem", "host.vps.2-8");
        let Some(spec) = data
            .catalog
            .parts
            .get(item)
            .filter(|spec| spec.family == "hosts")
        else {
            continue;
        };
        let scale = (number(&zone.props, "vcpu", spec.capacity.vcpu)
            / spec.capacity.vcpu.max(0.001))
        .max(number(&zone.props, "ramGb", spec.capacity.ram_gb) / spec.capacity.ram_gb.max(0.001))
        .max(1.0);
        if let Some(price) = data.prices.items.get(item) {
            lines.push(CostLine {
                item: item.into(),
                part_id: Some(zone.id.clone()),
                quantity: scale,
                unit: "month".into(),
                unit_cost_usd: price.usd,
                cost_usd_month: price.usd * scale,
            });
        }
    }
    for part in &board.parts {
        let spec = &data.catalog.parts[&part.part_type];
        if spec.behaviour == BehaviourKind::Path {
            if let Some(price) = data.prices.items.get(&spec.price_item) {
                lines.push(CostLine {
                    item: spec.price_item.clone(),
                    part_id: Some(part.id.clone()),
                    quantity: 1.0,
                    unit: "month".into(),
                    unit_cost_usd: price.usd,
                    cost_usd_month: price.usd,
                });
            }
            continue;
        }
        if let Some(line) = crate::billing::storage(part, &data.prices) {
            lines.push(line);
        }
        let spec = &data.catalog.parts[&part.part_type];
        if host_index(board, part).is_some() && !flag(&part.props, "managed", false) {
            continue;
        }
        if let Some(price) = data.prices.items.get(&spec.price_item) {
            let scale = number(&part.props, "replicas", 1.0)
                * (number(&part.props, "vcpu", spec.capacity.vcpu) / spec.capacity.vcpu.max(0.001))
                    .max(
                        number(&part.props, "ramGb", spec.capacity.ram_gb)
                            / spec.capacity.ram_gb.max(0.001),
                    );
            let quantity = if spec.family == "clients" { 1.0 } else { scale };
            lines.push(CostLine {
                item: spec.price_item.clone(),
                part_id: Some(part.id.clone()),
                quantity,
                unit: "month".into(),
                unit_cost_usd: price.usd,
                cost_usd_month: quantity * price.usd,
            });
        }
    }
    lines.sort_by(|a, b| a.part_id.cmp(&b.part_id).then(a.item.cmp(&b.item)));
    lines
}

pub(crate) fn path_parts_allowed(
    level: &LevelSpec,
    board: &BoardSnapshot,
    data: &Resources,
) -> bool {
    use cogore_content::lab_scope::{LabPartScope, trusted_lab_part_scope};
    path_parts_allowed_for(
        trusted_lab_part_scope(level) == Some(LabPartScope::Path),
        board,
        data,
    )
}
pub(crate) fn path_parts_allowed_for(
    path_level: bool,
    board: &BoardSnapshot,
    data: &Resources,
) -> bool {
    use cogore_content::lab_scope::{LabPartScope, lab_part_scope};
    board.parts.iter().all(|part| {
        data.catalog.parts.get(&part.part_type).is_none_or(|spec| {
            spec.behaviour != BehaviourKind::Path
                || (path_level
                    && data
                        .prices
                        .items
                        .get(&spec.price_item)
                        .is_some_and(|price| {
                            price.unit == cogore_content::PriceUnit::Month
                                && price.usd.is_finite()
                                && price.usd >= 0.0
                        }))
        })
    }) && board.zones.iter().all(|zone| {
        zone.zone_type != ZoneType::Host
            || zone
                .props
                .get("priceItem")
                .and_then(PropertyValue::text)
                .is_none_or(|item| {
                    lab_part_scope(item) != Some(LabPartScope::Path)
                        && data
                            .catalog
                            .parts
                            .get(item)
                            .is_none_or(|part| part.behaviour != BehaviourKind::Path)
                        && !data.catalog.parts.values().any(|part| {
                            part.behaviour == BehaviourKind::Path && part.price_item == item
                        })
                })
    })
}

/// Borrowed checked header fields. Path implements this private view only for
/// a header obtained from its immutable pack, with no other lab enum decoder.
pub(crate) trait BoardLevelRules {
    fn given(&self) -> &BoardSnapshot;
    fn limits(&self) -> &cogore_content::Limits;
    fn price_table(&self) -> &str;
    fn level_type(&self) -> LevelType;
    fn tune_controls(&self) -> Option<&cogore_content::TuneControls>;
    fn events(&self) -> &[cogore_content::Event];
    fn traffic_classes(&self) -> &[cogore_content::TrafficClass];
    fn part_scope_valid(&self, board: &BoardSnapshot, data: &Resources) -> bool;
    fn queue_anchor_matches(&self, old: &Part, part: &Part, data: &Resources) -> bool;
    fn replica_violations(
        &self,
        given: &BoardSnapshot,
        board: &BoardSnapshot,
    ) -> Option<Vec<String>>;
    /// Survive wave events. A level with no waves has none.
    fn wave_events(&self) -> Vec<cogore_content::Event> {
        vec![]
    }
}
impl BoardLevelRules for LevelSpec {
    fn wave_events(&self) -> Vec<cogore_content::Event> {
        crate::ext::survive(self)
            .iter()
            .flat_map(|survive| survive.waves.iter().flat_map(|wave| wave.events.clone()))
            .collect()
    }
    fn given(&self) -> &BoardSnapshot {
        &self.given
    }
    fn limits(&self) -> &cogore_content::Limits {
        &self.limits
    }
    fn price_table(&self) -> &str {
        &self.price_table
    }
    fn level_type(&self) -> LevelType {
        self.level_type
    }
    fn tune_controls(&self) -> Option<&cogore_content::TuneControls> {
        self.tune_controls.as_ref()
    }
    fn events(&self) -> &[cogore_content::Event] {
        &self.events
    }
    fn traffic_classes(&self) -> &[cogore_content::TrafficClass] {
        &self.traffic.classes
    }
    fn part_scope_valid(&self, board: &BoardSnapshot, data: &Resources) -> bool {
        cogore_content::lab_scope::validate_lab_part_scope(self, board).is_ok()
            && path_parts_allowed(self, board, data)
    }
    fn queue_anchor_matches(&self, old: &Part, part: &Part, data: &Resources) -> bool {
        locked_queue_anchor_matches(self, old, part, data)
    }
    fn replica_violations(
        &self,
        given: &BoardSnapshot,
        board: &BoardSnapshot,
    ) -> Option<Vec<String>> {
        (crate::ext::ON && !self.replication_timing.is_empty())
            .then(|| cogore_content::replication_timing_violations(self, given, board))
    }
}
pub fn check(level: &LevelSpec, board: &BoardSnapshot, data: &Resources) -> BoardCheck {
    check_with_rules(level, board, data)
}
pub(crate) fn check_with_rules(
    level: &impl BoardLevelRules,
    board: &BoardSnapshot,
    data: &Resources,
) -> BoardCheck {
    let mut result = BoardCheck {
        valid: true,
        cost_usd_month: 0.0,
        limits: vec![],
        issues: vec![],
    };
    let canonical = match cogore_content::canonicalize(board, &data.catalog) {
        Ok(board) => board,
        Err(error) => {
            result.valid = false;
            result.issues.push(BoardIssue {
                code: "board.invalid".into(),
                severity: IssueSeverity::Error,
                node_id: Some(error.path),
                connection_id: None,
                text_key: "sim.board.invalid".into(),
            });
            return result;
        }
    };
    let board = &canonical;
    let given = cogore_content::canonicalize(level.given(), &data.catalog).ok();
    let limits = level.limits();
    result.cost_usd_month = invoice_for(board, data, &limits.billed_items, level.traffic_classes())
        .iter()
        .map(|line| line.cost_usd_month)
        .sum();
    let mut add = |kind, pass, measured, maximum, part_ids: Vec<String>, key: &str| {
        result.valid &= pass;
        result.limits.push(LimitResult {
            kind,
            pass,
            measured,
            maximum,
            part_ids,
            text_key: key.into(),
        });
    };
    add(
        LimitKind::BoardIntegrity,
        board.parts.len() + board.zones.len() <= 500
            && board.connections.len() <= 1500
            && board.catalog_version == data.catalog.version
            && board.price_table == data.prices.version
            && level.price_table() == data.prices.version
            && level.part_scope_valid(board, data),
        None,
        None,
        vec![],
        "sim.board.limits",
    );
    if let Some(maximum) = limits.budget_usd_per_month {
        add(
            LimitKind::Budget,
            result.cost_usd_month <= maximum,
            Some(result.cost_usd_month),
            Some(maximum),
            vec![],
            "sim.limit.budget",
        );
    }
    let count = player_parts_given(level.given(), board);
    if let Some(maximum) = limits.max_parts {
        add(
            LimitKind::MaxParts,
            count <= maximum,
            Some(count as f64),
            Some(maximum as f64),
            vec![],
            "sim.limit.parts",
        );
    }
    let given_ids: Vec<_> = level.given().parts.iter().map(|part| &part.id).collect();
    let banned: Vec<_> = board
        .parts
        .iter()
        .filter(|part| limits.banned_parts.contains(&part.part_type))
        .map(|part| part.id.clone())
        .collect();
    add(
        LimitKind::BannedParts,
        banned.is_empty(),
        None,
        None,
        banned,
        "sim.limit.banned",
    );
    let disallowed: Vec<_> = board
        .parts
        .iter()
        .filter(|part| {
            !given_ids.contains(&&part.id)
                && !limits.allowed_parts.is_empty()
                && !limits.allowed_parts.contains(&part.part_type)
        })
        .map(|part| part.id.clone())
        .collect();
    add(
        LimitKind::AllowedParts,
        disallowed.is_empty(),
        None,
        None,
        disallowed,
        "sim.limit.allowed",
    );
    let mut locked = vec![];
    if let Some(given) = &given {
        for original in given.parts.iter().filter(|part| part.locked) {
            let valid = board.parts.iter().any(|part| {
                part.id == original.id
                    && part.part_type == original.part_type
                    && part.parent == original.parent
                    && part.locked
                    && (level.level_type() == LevelType::Tune
                        || part.props == original.props
                        || level.queue_anchor_matches(original, part, data))
            });
            if !valid {
                locked.push(original.id.clone());
            }
        }
        for original in given.zones.iter().filter(|zone| zone.locked) {
            if !board.zones.iter().any(|zone| {
                zone.id == original.id
                    && zone.zone_type == original.zone_type
                    && zone.parent == original.parent
                    && zone.props == original.props
                    && zone.locked
            }) {
                locked.push(original.id.clone());
            }
        }
    }
    add(
        LimitKind::LockedParts,
        locked.is_empty(),
        None,
        None,
        locked,
        "sim.limit.locked",
    );
    if limits.require_event_targets {
        let mut events = level.events().to_vec();
        events.extend(level.wave_events());
        let missing = missing_event_targets(&events, board);
        add(
            LimitKind::LockedParts,
            missing.is_empty(),
            None,
            None,
            missing,
            "sim.limit.eventTargets",
        );
    }
    if level.level_type() == LevelType::Tune {
        let valid = given.as_ref().is_some_and(|given| {
            given.parts.len() == board.parts.len()
                && given.parts.iter().all(|old| {
                    board.parts.iter().any(|part| {
                        part.id == old.id
                            && part.part_type == old.part_type
                            && part.parent == old.parent
                    })
                })
                && given.connections.len() == board.connections.len()
                && given.connections.iter().all(|old| {
                    board.connections.iter().any(|link| {
                        link.id == old.id
                            && link.from == old.from
                            && link.to == old.to
                            && link.protocol == old.protocol
                            && link.dir == old.dir
                            && link.latency == old.latency
                            && link.bandwidth == old.bandwidth
                            && link.loss == old.loss
                    })
                })
                && given.zones.len() == board.zones.len()
                && given.zones.iter().all(|old| {
                    board.zones.iter().any(|zone| {
                        zone.id == old.id
                            && zone.zone_type == old.zone_type
                            && zone.parent == old.parent
                    })
                })
        });
        add(
            LimitKind::BoardIntegrity,
            valid,
            None,
            None,
            vec![],
            "sim.limit.tuneTopology",
        );
    }
    if let (Some(policy), Some(given)) = (level.tune_controls(), &given) {
        let changed = cogore_content::tune_control_violations(policy, given, board);
        add(
            LimitKind::BoardIntegrity,
            changed.is_empty(),
            None,
            None,
            changed,
            "sim.limit.tuneControls",
        );
    }
    if let Some(given) = &given
        && let Some(changed) = level.replica_violations(given, board)
    {
        add(
            LimitKind::BoardIntegrity,
            changed.is_empty(),
            None,
            None,
            changed,
            "sim.limit.replicationTiming",
        );
    }
    if level.level_type() == LevelType::Fix {
        let mut changed_paths = vec![];
        if let Some(given) = &given {
            for old in &given.connections {
                let has_fault = level.events().iter().any(|event| match event {
                    cogore_content::Event::Cut { connection, .. }
                    | cogore_content::Event::Heal { connection, .. }
                    | cogore_content::Event::Loss { connection, .. } => connection == &old.id,
                    _ => false,
                });
                let fixed = matches!(old.latency, cogore_content::AutoOrNumber::Number(_))
                    || matches!(old.bandwidth, cogore_content::AutoOrNumber::Number(_))
                    || old.loss > 0.0
                    || has_fault;
                if !fixed {
                    continue;
                }
                let retained_endpoints = board.parts.iter().any(|part| part.id == old.from.node)
                    && board.parts.iter().any(|part| part.id == old.to.node);
                let candidate = board
                    .connections
                    .iter()
                    .find(|link| link.id == old.id || (link.from == old.from && link.to == old.to));
                if retained_endpoints
                    && candidate.is_none_or(|link| {
                        link.from != old.from
                            || link.to != old.to
                            || link.latency != old.latency
                            || link.bandwidth != old.bandwidth
                            || link.loss != old.loss
                            || (has_fault && link.id != old.id)
                    })
                {
                    changed_paths.push(old.id.clone());
                }
            }
        }
        add(
            LimitKind::BoardIntegrity,
            changed_paths.is_empty(),
            None,
            None,
            changed_paths,
            "sim.limit.fixedConnection",
        );
    }
    if let (Some(lock), Some(given)) = (&limits.link_lock, &given) {
        let changed = link_lock_violations(lock, given, board);
        add(
            LimitKind::BoardIntegrity,
            changed.is_empty(),
            None,
            None,
            changed,
            "sim.limit.fixedConnection",
        );
    }
    let mut fixed_measurements = vec![];
    let invalid_retention: Vec<_> = board
        .parts
        .iter()
        .filter(|part| part.part_type == "db.timeseries")
        .filter(|part| {
            crate::retention::RetentionState::new(part, level.traffic_classes())
                .is_ok_and(|state| !state.valid())
        })
        .map(|part| part.id.clone())
        .collect();
    add(
        LimitKind::BoardIntegrity,
        invalid_retention.is_empty(),
        None,
        None,
        invalid_retention,
        "sim.limit.retention",
    );
    for part in &board.parts {
        let original = given.as_ref().and_then(|given| {
            given
                .parts
                .iter()
                .find(|given| given.id == part.id && given.part_type == part.part_type)
        });
        let spec = &data.catalog.parts[&part.part_type];
        for (key, property) in &spec.props {
            if !property.editable() {
                let default = property.default_value();
                let scenario = if part.part_type == "iot.mqtt"
                    && matches!(
                        key.as_str(),
                        "subscriberCount" | "offlineFraction" | "subscriberReconnectS"
                    ) {
                    given.as_ref().and_then(|given| {
                        given.parts.iter().find(|part| part.part_type == "iot.mqtt")
                    })
                } else if matches!(
                    key.as_str(),
                    "hotRowShare"
                        | "rows"
                        | "queryOffset"
                        | "pageSize"
                        | "datasetGb"
                        | "writeAmplification"
                        | "compactionStallMb"
                        | "initialCompactionDebtMb"
                        | "initialEntries"
                        | "snapshotBytes"
                ) {
                    given.as_ref().and_then(|given| {
                        given.parts.iter().find(|candidate| {
                            data.catalog.parts[&candidate.part_type].behaviour == spec.behaviour
                                && candidate
                                    .props
                                    .get(key)
                                    .is_some_and(|value| value != &default)
                        })
                    })
                } else {
                    (part.part_type == "edge.cdn" && key == "edgeLocations")
                        .then(|| {
                            given.as_ref().and_then(|given| {
                                given.parts.iter().find(|part| part.part_type == "edge.cdn")
                            })
                        })
                        .flatten()
                };
                let expected = original
                    .or(scenario)
                    .and_then(|given| given.props.get(key))
                    .unwrap_or(&default);
                if part.props.get(key) != Some(expected) {
                    fixed_measurements.push(part.id.clone());
                    break;
                }
            }
        }
    }
    add(
        LimitKind::BoardIntegrity,
        fixed_measurements.is_empty(),
        None,
        None,
        fixed_measurements,
        "sim.limit.fixedMeasurement",
    );
    let mut missing_storage_work = vec![];
    if let Some(given) = &given {
        for source in &given.parts {
            let source_spec = &data.catalog.parts[&source.part_type];
            if !matches!(
                source_spec.behaviour,
                BehaviourKind::SqlDb | BehaviourKind::KvDb | BehaviourKind::Log
            ) {
                continue;
            }
            let facts = [
                "hotRowShare",
                "queryOffset",
                "pageSize",
                "datasetGb",
                "writeAmplification",
                "compactionStallMb",
                "initialCompactionDebtMb",
                "initialEntries",
                "snapshotBytes",
            ];
            let has_facts = facts.iter().any(|key| {
                source_spec.props.get(*key).is_some_and(|property| {
                    source.props.get(*key) != Some(&property.default_value())
                })
            });
            if has_facts
                && !board.parts.iter().any(|candidate| {
                    data.catalog.parts[&candidate.part_type].behaviour == source_spec.behaviour
                        && facts.iter().all(|key| {
                            !source_spec.props.contains_key(*key)
                                || source.props.get(*key) == candidate.props.get(*key)
                        })
                })
            {
                missing_storage_work.push(source.id.clone());
            }
        }
    }
    add(
        LimitKind::BoardIntegrity,
        missing_storage_work.is_empty(),
        None,
        None,
        missing_storage_work,
        "sim.limit.storageWorkload",
    );
    if given.as_ref().is_some_and(|given| {
        given.parts.iter().any(|part| {
            part.part_type == "iot.mqtt" && number(&part.props, "subscriberCount", 0.0) > 0.0
        })
    }) {
        add(
            LimitKind::BoardIntegrity,
            board.parts.iter().any(|part| part.part_type == "iot.mqtt"),
            None,
            None,
            vec![],
            "sim.limit.subscriberWorkload",
        );
    }
    if given.as_ref().is_some_and(|given| {
        given.parts.iter().any(|part| {
            part.part_type == "edge.cdn" && number(&part.props, "edgeLocations", 1.0) > 1.0
        })
    }) {
        add(
            LimitKind::BoardIntegrity,
            board.parts.iter().any(|part| part.part_type == "edge.cdn"),
            None,
            None,
            vec![],
            "sim.limit.edgePopulation",
        );
    }
    let bad_regions: Vec<_> = board
        .parts
        .iter()
        .filter(|part| {
            data.catalog.parts[&part.part_type].family != "clients"
                && !limits.regions.is_empty()
                && !limits
                    .regions
                    .iter()
                    .any(|region| region.as_str() == text(&part.props, "region", "eu-central"))
        })
        .map(|part| part.id.clone())
        .collect();
    add(
        LimitKind::Regions,
        bad_regions.is_empty(),
        None,
        None,
        bad_regions,
        "sim.limit.regions",
    );
    if limits.managed_services == Some(false) {
        let managed = board
            .parts
            .iter()
            .filter(|part| flag(&part.props, "managed", false))
            .map(|part| part.id.clone())
            .collect::<Vec<_>>();
        add(
            LimitKind::ManagedServices,
            managed.is_empty(),
            None,
            None,
            managed,
            "sim.limit.managed",
        );
    }
    if let Some(hosts) = &limits.hosts {
        let mut bad = vec![];
        for fixed in &hosts.fixed {
            if !board.zones.iter().any(|zone| {
                zone.id == fixed.id
                    && zone.zone_type == ZoneType::Host
                    && number(&zone.props, "vcpu", 0.0) == fixed.vcpu
                    && number(&zone.props, "ramGb", 0.0) == fixed.ram_gb
                    && number(&zone.props, "diskGb", 0.0) == fixed.disk_gb
                    && number(&zone.props, "nicMbps", 0.0) == fixed.nic_mbps
            }) {
                bad.push(fixed.id.clone());
            }
        }
        if !hosts.allow_new {
            bad.extend(
                board
                    .zones
                    .iter()
                    .filter(|zone| {
                        zone.zone_type == ZoneType::Host
                            && !hosts.fixed.iter().any(|host| host.id == zone.id)
                    })
                    .map(|zone| zone.id.clone()),
            );
        }
        add(
            LimitKind::Hosts,
            bad.is_empty(),
            None,
            None,
            bad,
            "sim.limit.hosts",
        );
    }
    for (index, host) in board
        .zones
        .iter()
        .enumerate()
        .filter(|(_, zone)| zone.zone_type == ZoneType::Host)
    {
        let children: Vec<_> = board
            .parts
            .iter()
            .filter(|part| host_index(board, part) == Some(index))
            .collect();
        let cpu: f64 = children
            .iter()
            .map(|part| number(&part.props, "vcpu", 0.0) * number(&part.props, "replicas", 1.0))
            .sum();
        let ram: f64 = children
            .iter()
            .map(|part| number(&part.props, "ramGb", 0.0) * number(&part.props, "replicas", 1.0))
            .sum();
        let disk: f64 = children
            .iter()
            .map(|part| number(&part.props, "diskGb", 0.0) * number(&part.props, "replicas", 1.0))
            .sum();
        for (used, key, text_key) in [
            (cpu, "vcpu", "sim.limit.hostCpu"),
            (ram, "ramGb", "sim.limit.hostRam"),
            (disk, "diskGb", "sim.limit.hostDisk"),
        ] {
            let maximum = number(&host.props, key, 0.0);
            add(
                LimitKind::HostCapacity,
                used <= maximum + 1e-6,
                Some(used),
                Some(maximum),
                vec![host.id.clone()],
                text_key,
            );
        }
        add(
            LimitKind::HostCapacity,
            data.catalog
                .parts
                .get(text(&host.props, "priceItem", "host.vps.2-8"))
                .is_some_and(|spec| {
                    spec.family == "hosts"
                        && spec.props.get("cpuClass").is_none_or(|property| {
                            property.default_value().text()
                                == Some(text(&host.props, "cpuClass", "shared"))
                        })
                }),
            None,
            None,
            vec![host.id.clone()],
            "sim.limit.hostPrice",
        );
    }
    result
}
