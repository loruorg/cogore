use crate::{Error, MAX_DOCUMENT_BYTES};
use cogore_content::BoardSnapshot;
use serde_json::{Value, json};
use yrs::{
    Any, Doc, Map, MapPrelim, MapRef, ReadTxn, StateVector, TextPrelim, Transact, Update,
    updates::{decoder::Decode, encoder::Encode},
};

// Yrs 0.28 direct v2 state encoding can create an invalid update after remote edits.
// Decode the complete v1 update, then use Update v2 encoding. Partition tests cover this path.
pub fn encode(doc: &Doc) -> Vec<u8> {
    Update::decode_v1(
        &doc.transact()
            .encode_state_as_update_v1(&StateVector::default()),
    )
    .expect("Yrs writes a valid update")
    .encode_v2()
}

pub fn title(doc: &Doc) -> Result<String, Error> {
    let txn = doc.transact();
    match txn
        .get_map("meta")
        .ok_or(Error::Invalid)?
        .get(&txn, "title")
    {
        Some(yrs::Out::Any(Any::String(value))) => Ok(value.to_string()),
        _ => Err(Error::Invalid),
    }
}

pub fn decode(bytes: &[u8]) -> Result<Doc, Error> {
    if bytes.len() > MAX_DOCUMENT_BYTES {
        return Err(Error::Limit);
    }
    let doc = Doc::new();
    for root in ["meta", "nodes", "links"] {
        doc.get_or_insert_map(root);
    }
    doc.transact_mut()
        .apply_update(Update::decode_v2(bytes).map_err(|_| Error::Invalid)?)
        .map_err(|_| Error::Invalid)?;
    complete(&doc)?;
    crate::validate::document(&doc)?;
    Ok(doc)
}

fn complete(doc: &Doc) -> Result<(), Error> {
    let txn = doc.transact();
    if txn.store().pending_update().is_some() || txn.store().pending_ds().is_some() {
        return Err(Error::Causal);
    }
    Ok(())
}

pub fn candidate(doc: &Doc, bytes: &[u8]) -> Result<Doc, Error> {
    if bytes.len() > crate::MAX_UPDATE_BYTES {
        return Err(Error::Limit);
    }
    let next = decode(&encode(doc))?;
    next.transact_mut()
        .apply_update(Update::decode_v1(bytes).map_err(|_| Error::Invalid)?)
        .map_err(|_| Error::Invalid)?;
    // Request missing causal data before acceptance. An incomplete update must never
    // receive a durable echo or enter a snapshot. This also avoids the Yrs 0.28
    // pending-update v2 encode defect covered by the partition regression test.
    complete(&next)?;
    if encode(&next).len() > MAX_DOCUMENT_BYTES {
        return Err(Error::Limit);
    }
    crate::validate::document(&next)?;
    Ok(next)
}

pub fn snapshot_json(bytes: &[u8]) -> Result<Value, Error> {
    use yrs::types::ToJson;
    let doc = decode(bytes)?;
    let txn = doc.transact();
    let mut roots = serde_json::Map::new();
    for (name, value) in txn.root_refs() {
        let mut json = String::new();
        value.to_json(&txn).to_json(&mut json);
        roots.insert(
            name.to_owned(),
            serde_json::from_str(&json).map_err(|_| Error::Invalid)?,
        );
    }
    Ok(Value::Object(roots))
}

pub fn from_board(
    board: &BoardSnapshot,
    title: &str,
    level: Option<&str>,
    now: &str,
) -> Result<Doc, Error> {
    // A Y.Map would overwrite duplicate source IDs before document validation.
    let mut ids = std::collections::BTreeSet::new();
    for id in board
        .parts
        .iter()
        .map(|part| &part.id)
        .chain(board.zones.iter().map(|zone| &zone.id))
        .chain(board.connections.iter().map(|connection| &connection.id))
    {
        if !cogore_content::is_valid_board_id(id) || !ids.insert(id) {
            return Err(Error::Invalid);
        }
    }
    let doc = Doc::new();
    let meta = doc.get_or_insert_map("meta");
    let nodes = doc.get_or_insert_map("nodes");
    let links = doc.get_or_insert_map("links");
    {
        let mut txn = doc.transact_mut();
        for (key,value) in json!({"schema":board.schema,"title":title,"levelId":level,"stageId":null,"seed":"1","createdAt":now,"routing":"trace","catalogVersion":board.catalog_version,"priceTable":board.price_table}).as_object().unwrap() {
            meta.insert(&mut txn, key.as_str(), any(value)?);
        }
        let value = serde_json::to_value(board).map_err(|_| Error::Invalid)?;
        for (kind, field) in [("part", "parts"), ("zone", "zones")] {
            for (index, node) in value[field]
                .as_array()
                .ok_or(Error::Invalid)?
                .iter()
                .enumerate()
            {
                let id = node["id"].as_str().ok_or(Error::Invalid)?;
                let map = nodes.insert(&mut txn, id, MapPrelim::default());
                for (key, value) in node.as_object().ok_or(Error::Invalid)? {
                    if key != "id" && key != "props" {
                        map.insert(&mut txn, key.as_str(), any(value)?);
                    }
                }
                map.insert(&mut txn, "kind", kind);
                map.insert(&mut txn, "v", 1);
                map.insert(&mut txn, "z", format!("{index:08}"));
                if map.get(&txn, "parent").is_none() {
                    map.insert(&mut txn, "parent", Any::Null);
                }
                if map.get(&txn, "locked").is_none() {
                    map.insert(&mut txn, "locked", false);
                }
                map.insert(&mut txn, "label", TextPrelim::new(""));
                let props = map.insert(&mut txn, "props", MapPrelim::default());
                if let Some(values) = node["props"].as_object() {
                    insert_values(&props, &mut txn, values)?;
                }
            }
        }
        for link in value["connections"].as_array().ok_or(Error::Invalid)? {
            let id = link["id"].as_str().ok_or(Error::Invalid)?;
            let map = links.insert(&mut txn, id, MapPrelim::default());
            for (key, value) in link.as_object().ok_or(Error::Invalid)? {
                if key != "id" {
                    map.insert(&mut txn, key.as_str(), any(value)?);
                }
            }
        }
    }
    crate::validate::document(&doc)?;
    Ok(doc)
}
fn insert_values(
    map: &MapRef,
    txn: &mut yrs::TransactionMut<'_>,
    values: &serde_json::Map<String, Value>,
) -> Result<(), Error> {
    for (key, value) in values {
        map.insert(txn, key.as_str(), any(value)?);
    }
    Ok(())
}
fn any(value: &Value) -> Result<Any, Error> {
    Any::from_json(&value.to_string()).map_err(|_| Error::Invalid)
}

/// Project the same physics fields as the browser's simulationSnapshot helper.
/// Labels, notes, wire paths, and other view data never become simulator input.
pub fn simulation_snapshot(doc: &Doc) -> Result<BoardSnapshot, Error> {
    use yrs::types::ToJson;
    let txn = doc.transact();
    let json = |name: &str| -> Result<Value, Error> {
        let map = txn.get_map(name).ok_or(Error::Invalid)?;
        let mut value = String::new();
        map.to_json(&txn).to_json(&mut value);
        serde_json::from_str(&value).map_err(|_| Error::Invalid)
    };
    let meta = json("meta")?;
    let nodes = json("nodes")?;
    let links = json("links")?;
    let nodes = nodes.as_object().ok_or(Error::Invalid)?;
    let mut board = serde_json::json!({"schema":meta["schema"],"catalogVersion":meta["catalogVersion"],"priceTable":meta["priceTable"],"parts":[],"zones":[],"connections":[]});
    for (id, node) in nodes {
        if matches!(node["kind"].as_str(), Some("part" | "zone"))
            && let Some(region) = node["props"].get("region")
        {
            serde_json::from_value::<cogore_content::RegionId>(region.clone())
                .map_err(|_| Error::Invalid)?;
        }
        let target = match node["kind"].as_str() {
            Some("part") => "parts",
            Some("zone")
                if matches!(
                    node["type"].as_str(),
                    Some(
                        "zone.die"
                            | "zone.core"
                            | "zone.numa"
                            | "zone.datacenter"
                            | "zone.row"
                            | "zone.rack"
                            | "zone.power"
                            | "zone.region"
                            | "zone.az"
                            | "zone.vpc"
                            | "zone.host"
                    )
                ) =>
            {
                "zones"
            }
            _ => continue,
        };
        let mut value = serde_json::Map::new();
        value.insert("id".into(), Value::String(id.clone()));
        for key in ["type", "x", "y", "parent", "locked"] {
            if let Some(field) = node.get(key) {
                value.insert(key.into(), field.clone());
            }
        }
        let props = node["props"]
            .as_object()
            .ok_or(Error::Invalid)?
            .iter()
            .filter(|(key, v)| {
                matches!(key.as_str(), "lat" | "lon" | "region")
                    || v.is_boolean()
                    || v.is_string()
                    || v.is_number()
                    || v.as_array().is_some_and(|a| a.iter().all(Value::is_string))
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        value.insert("props".into(), Value::Object(props));
        if target == "zones" {
            for key in ["w", "h"] {
                value.insert(key.into(), node.get(key).cloned().unwrap_or(json!(0)));
            }
        }
        board[target]
            .as_array_mut()
            .expect("array")
            .push(Value::Object(value));
    }
    for (id, link) in links.as_object().ok_or(Error::Invalid)? {
        // Validate physical fields even when the dangling link is not projected.
        if let Some(medium) = link.get("medium") {
            serde_json::from_value::<cogore_content::Medium>(medium.clone())
                .map_err(|_| Error::Invalid)?;
        }
        if let Some(length) = link.get("lengthM") {
            let length = length.as_f64().ok_or(Error::Invalid)?;
            cogore_content::link_physics::length_m(length).map_err(|_| Error::Invalid)?;
        }
        if !["from", "to"].iter().all(|end| {
            link[end]["node"]
                .as_str()
                .is_some_and(|node| nodes.contains_key(node))
        }) {
            continue;
        }
        let mut value = serde_json::Map::new();
        value.insert("id".into(), Value::String(id.clone()));
        for key in [
            "from",
            "to",
            "protocol",
            "bandwidth",
            "latency",
            "medium",
            "lengthM",
            "tls",
            "loss",
            "timeoutMs",
            "retries",
            "backoff",
            "jitter",
            "pool",
            "dir",
            "cut",
        ] {
            if let Some(field) = link.get(key) {
                value.insert(key.into(), field.clone());
            }
        }
        board["connections"]
            .as_array_mut()
            .expect("array")
            .push(Value::Object(value));
    }
    let mut board: BoardSnapshot = serde_json::from_value(board).map_err(|_| Error::Invalid)?;
    for part in &mut board.parts {
        cogore_content::canonical_coordinates(&mut part.props).map_err(|_| Error::Invalid)?;
    }
    Ok(board)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use yrs::{Out, types::ToJson};
    #[test]
    fn link_physics_survives_sync_and_invalid_values_are_not_filtered_out() {
        let board: BoardSnapshot = serde_json::from_value(json!({
            "parts":[{"id":"a","type":"client.web","props":{"region":"eu-west"}},
                {"id":"b","type":"svc.api.node"}],
            "connections":[{"id":"link","from":{"node":"a","port":"out"},
                "to":{"node":"b","port":"in"},"protocol":"http2","medium":"hcf","lengthM":100.000001}]
        })).unwrap();
        let doc = from_board(&board, "Physics", None, "2026-10-04T00:00:00Z").unwrap();
        let bytes = encode(&doc);
        let before_state = doc.transact().state_vector();
        let before_snapshot = snapshot_json(&bytes).unwrap();
        let restored = decode(&bytes).unwrap();
        assert_eq!(simulation_snapshot(&restored).unwrap(), board);
        for (field, invalid) in [
            ("medium", json!(null)),
            ("medium", json!("fiber")),
            ("lengthM", json!(null)),
            ("lengthM", json!(0.0000001)),
            ("lengthM", json!(-1)),
        ] {
            let candidate = decode(&bytes).unwrap();
            let links = candidate.get_or_insert_map("links");
            let mut txn = candidate.transact_mut();
            let Out::YMap(link) = links.get(&txn, "link").unwrap() else {
                panic!("link")
            };
            link.insert(&mut txn, field, super::any(&invalid).unwrap());
            drop(txn);
            assert!(simulation_snapshot(&candidate).is_err());
            assert!(crate::validate::document(&candidate).is_err());
        }
        for invalid in [json!(null), json!({}), json!(false), json!("moon")] {
            let candidate = decode(&bytes).unwrap();
            let nodes = candidate.get_or_insert_map("nodes");
            let mut txn = candidate.transact_mut();
            let Out::YMap(node) = nodes.get(&txn, "a").unwrap() else {
                panic!("node")
            };
            let Out::YMap(props) = node.get(&txn, "props").unwrap() else {
                panic!("props")
            };
            props.insert(&mut txn, "region", super::any(&invalid).unwrap());
            drop(txn);
            assert!(simulation_snapshot(&candidate).is_err());
            assert!(crate::validate::document(&candidate).is_err());
        }
        let skipped_zone = decode(&bytes).unwrap();
        let nodes = skipped_zone.get_or_insert_map("nodes");
        let mut txn = skipped_zone.transact_mut();
        let Out::YMap(node) = nodes.get(&txn, "a").unwrap() else {
            panic!("node")
        };
        node.insert(&mut txn, "kind", "zone");
        node.insert(&mut txn, "type", "zone.unknown");
        let Out::YMap(props) = node.get(&txn, "props").unwrap() else {
            panic!("props")
        };
        props.insert(&mut txn, "region", "moon");
        drop(txn);
        assert!(simulation_snapshot(&skipped_zone).is_err());
        assert!(crate::validate::document(&skipped_zone).is_err());
        let dangling_link = decode(&bytes).unwrap();
        let links = dangling_link.get_or_insert_map("links");
        let mut txn = dangling_link.transact_mut();
        let Out::YMap(link) = links.get(&txn, "link").unwrap() else {
            panic!("link")
        };
        link.insert(
            &mut txn,
            "from",
            super::any(&json!({"node":"missing","port":"out"})).unwrap(),
        );
        link.insert(&mut txn, "medium", "fiber");
        drop(txn);
        assert!(simulation_snapshot(&dangling_link).is_err());
        assert!(crate::validate::document(&dangling_link).is_err());
        // Any-map key order is not a canonical byte format. Compare CRDT state
        // and saved values to detect mutations without depending on that order.
        assert_eq!(doc.transact().state_vector(), before_state);
        assert_eq!(snapshot_json(&encode(&doc)).unwrap(), before_snapshot);
    }
    #[test]
    fn span_placement_and_map_survive_sync_but_map_is_not_physical_input() {
        let board: BoardSnapshot = serde_json::from_value(json!({
            "parts":[{"id":"city","type":"client.web","props":{"lat":51.5074,"lon":180}}],
            "zones":[
                {"id":"rack","type":"zone.rack","w":100,"h":200},
                {"id":"a","type":"zone.power","w":100,"h":200,"props":{"feeds":["rack"]}},
                {"id":"b","type":"zone.power","w":100,"h":200,"props":{"feeds":["rack"]}}
            ]
        }))
        .unwrap();
        let doc = from_board(&board, "Map", None, "2026-10-04T00:00:00Z").unwrap();
        let meta = doc.get_or_insert_map("meta");
        meta.insert(
            &mut doc.transact_mut(),
            "map",
            super::any(&json!({"projection":"equirectangular"})).unwrap(),
        );
        let encoded = encode(&doc);
        let restored = decode(&encoded).unwrap();
        let view = snapshot_json(&encoded).unwrap();
        assert_eq!(view["meta"]["map"], json!({"projection":"equirectangular"}));
        let simulation = simulation_snapshot(&restored).unwrap();
        assert_eq!(simulation.zones.len(), 3);
        assert_eq!(
            simulation.parts[0].props["lon"],
            cogore_content::PropertyValue::Number(-180.0)
        );
        assert!(
            serde_json::to_value(simulation)
                .unwrap()
                .get("map")
                .is_none()
        );
        for invalid in [
            json!(null),
            json!({}),
            json!({"projection":"mercator"}),
            json!({"projection":"equirectangular","zoom":1}),
        ] {
            meta.insert(
                &mut doc.transact_mut(),
                "map",
                super::any(&invalid).unwrap(),
            );
            assert!(decode(&encode(&doc)).is_err());
        }
    }

    #[test]
    fn sync_rejects_dangling_feeds_and_malformed_physical_coordinates() {
        let board: BoardSnapshot = serde_json::from_value(json!({
            "parts":[{"id":"city","type":"client.web","props":{"lat":0,"lon":0}}],
            "zones":[{"id":"rack","type":"zone.rack","w":100,"h":200},
                {"id":"a","type":"zone.power","w":100,"h":200,"props":{"feeds":["rack"]}}]
        }))
        .unwrap();
        let doc = from_board(&board, "Map", None, "2026-10-04T00:00:00Z").unwrap();
        let bytes = encode(&doc);
        for invalid in [json!(null), json!({"bad":true}), json!("0"), json!(91)] {
            let candidate = decode(&bytes).unwrap();
            let nodes = candidate.get_or_insert_map("nodes");
            let mut txn = candidate.transact_mut();
            let Out::YMap(city) = nodes.get(&txn, "city").unwrap() else {
                panic!("city")
            };
            let Out::YMap(props) = city.get(&txn, "props").unwrap() else {
                panic!("props")
            };
            props.insert(&mut txn, "lat", super::any(&invalid).unwrap());
            props.insert(&mut txn, "lon", super::any(&invalid).unwrap());
            drop(txn);
            assert!(crate::validate::document(&candidate).is_err());
            assert_eq!(encode(&doc), bytes);
        }
        let nodes = doc.get_or_insert_map("nodes");
        nodes.remove(&mut doc.transact_mut(), "rack");
        assert!(crate::validate::document(&doc).is_err());
    }
    #[test]
    fn simulation_projection_keeps_physics_and_excludes_private_notes_and_labels() {
        let board: BoardSnapshot=serde_json::from_value(json!({"parts":[{"id":"part","type":"svc.api.node","x":1,"y":2,"props":{"replicas":2,"codec":"json"}}],"zones":[],"connections":[]})).unwrap();
        let doc = from_board(&board, "Private title", None, "2026-10-03T00:00:00Z").unwrap();
        let nodes = doc.get_or_insert_map("nodes");
        {
            let mut txn = doc.transact_mut();
            let yrs::Out::YMap(part) = nodes.get(&txn, "part").unwrap() else {
                panic!("part map")
            };
            part.insert(&mut txn, "label", TextPrelim::new("Private label"));
            let yrs::Out::YMap(props) = part.get(&txn, "props").unwrap() else {
                panic!("properties map")
            };
            props.insert(
                &mut txn,
                "futureCosmetic",
                super::any(&json!({"color":"blue"})).unwrap(),
            );
            let note = nodes.insert(&mut txn, "note", MapPrelim::default());
            note.insert(&mut txn, "kind", "note");
            note.insert(&mut txn, "type", "note.text");
            note.insert(&mut txn, "label", TextPrelim::new("Private note"));
        }
        assert_eq!(
            serde_json::to_value(simulation_snapshot(&doc).unwrap()).unwrap(),
            serde_json::to_value(board).unwrap()
        );
    }

    #[test]
    fn invalid_updates_leave_prior_state_unchanged() {
        let doc = from_board(
            &BoardSnapshot::default(),
            "Valid",
            None,
            "2026-10-03T00:00:00Z",
        )
        .unwrap();
        let before = encode(&doc);
        let other = decode(&before).unwrap();
        let vector = other.transact().state_vector();
        other
            .get_or_insert_map("meta")
            .insert(&mut other.transact_mut(), "schema", 2);
        let update = other.transact().encode_state_as_update_v1(&vector);
        assert!(candidate(&doc, &update).is_err());
        assert_eq!(encode(&doc), before);
        assert!(candidate(&doc, &vec![0; crate::MAX_UPDATE_BYTES + 1]).is_err());
    }
    #[test]
    fn shared_id_rules_reject_source_duplicates_and_invalid_sync_references() {
        let board: BoardSnapshot = serde_json::from_value(json!({
            "parts":[{"id":"part","type":"svc.api.node"}],
            "connections":[{"id":"link","from":{"node":"part","port":"out.http"},
                "to":{"node":"part","port":"in.http"},"protocol":"http1"}]
        }))
        .unwrap();
        let make = |board: &BoardSnapshot| from_board(board, "IDs", None, "2026-10-03T00:00:00Z");
        let mut duplicate = board.clone();
        duplicate.parts.push(duplicate.parts[0].clone());
        assert!(matches!(make(&duplicate), Err(Error::Invalid)));
        duplicate = board.clone();
        duplicate.connections[0].id = "part".into();
        assert!(matches!(make(&duplicate), Err(Error::Invalid)));
        let collision = make(&board).unwrap();
        {
            let mut txn = collision.transact_mut();
            let links = txn.get_map("links").unwrap();
            let yrs::Out::YMap(link) = links.get(&txn, "link").unwrap() else {
                panic!("link map")
            };
            let fields: Vec<_> = link
                .iter(&txn)
                .map(|(key, value)| {
                    let yrs::Out::Any(value) = value else {
                        panic!("link value")
                    };
                    (key.to_owned(), value)
                })
                .collect();
            let copy = links.insert(&mut txn, "part", MapPrelim::default());
            for (key, value) in fields {
                copy.insert(&mut txn, key, value);
            }
        }
        assert!(matches!(
            crate::validate::document(&collision),
            Err(Error::Invalid)
        ));
        for invalid in [
            "",
            "visit evil.example",
            "a/b",
            "é",
            "a\n",
            "012345678901234567890123456789012",
        ] {
            let mut source = board.clone();
            source.parts[0].id = invalid.into();
            assert!(matches!(make(&source), Err(Error::Invalid)), "{invalid:?}");
            for reference in ["parent", "from", "to"] {
                let doc = make(&board).unwrap();
                let before = encode(&doc);
                let other = decode(&before).unwrap();
                let vector = other.transact().state_vector();
                {
                    let mut txn = other.transact_mut();
                    let (root, id) = if reference == "parent" {
                        ("nodes", "part")
                    } else {
                        ("links", "link")
                    };
                    let yrs::Out::YMap(map) = txn.get_map(root).unwrap().get(&txn, id).unwrap()
                    else {
                        panic!("entity map")
                    };
                    let value = if reference == "parent" {
                        json!(invalid)
                    } else {
                        json!({"node":invalid,"port":"out.http"})
                    };
                    map.insert(&mut txn, reference, super::any(&value).unwrap());
                }
                let update = other.transact().encode_state_as_update_v1(&vector);
                assert!(
                    matches!(candidate(&doc, &update), Err(Error::Invalid)),
                    "{reference}: {invalid:?}"
                );
                assert_eq!(
                    snapshot_json(&encode(&doc)).unwrap(),
                    snapshot_json(&before).unwrap()
                );
                assert_eq!(doc.transact().state_vector(), vector);
            }
        }
        let mut boundary = board;
        boundary.parts[0].id = format!("A_{}-z", "0".repeat(28));
        boundary.connections[0].from.node = boundary.parts[0].id.clone();
        boundary.connections[0].to.node = boundary.parts[0].id.clone();
        assert_eq!(boundary.parts[0].id.len(), 32);
        assert!(make(&boundary).is_ok());
    }
    #[test]
    fn node_link_and_document_limits_reject_large_data() {
        let doc = from_board(
            &BoardSnapshot::default(),
            "Limits",
            None,
            "2026-10-03T00:00:00Z",
        )
        .unwrap();
        let nodes = doc.get_or_insert_map("nodes");
        {
            let mut txn = doc.transact_mut();
            for i in 0..501 {
                nodes.insert(&mut txn, format!("n{i}"), MapPrelim::default());
            }
        }
        assert!(matches!(crate::validate::document(&doc), Err(Error::Limit)));
        let doc = from_board(
            &BoardSnapshot::default(),
            "Limits",
            None,
            "2026-10-03T00:00:00Z",
        )
        .unwrap();
        let links = doc.get_or_insert_map("links");
        {
            let mut txn = doc.transact_mut();
            for i in 0..1501 {
                links.insert(&mut txn, format!("l{i}"), MapPrelim::default());
            }
        }
        assert!(matches!(crate::validate::document(&doc), Err(Error::Limit)));
        let mut doc = from_board(
            &BoardSnapshot::default(),
            "Limits",
            None,
            "2026-10-03T00:00:00Z",
        )
        .unwrap();
        for index in 0..30 {
            let next = decode(&encode(&doc)).unwrap();
            let vector = next.transact().state_vector();
            next.get_or_insert_map("meta").insert(
                &mut next.transact_mut(),
                format!("future{index}"),
                "x".repeat(100_000),
            );
            let update = next.transact().encode_state_as_update_v1(&vector);
            match candidate(&doc, &update) {
                Ok(next) => doc = next,
                Err(Error::Limit) => {
                    assert!(encode(&doc).len() <= MAX_DOCUMENT_BYTES);
                    return;
                }
                Err(error) => panic!("{error}"),
            }
        }
        panic!("The full document size limit must apply across small updates");
    }
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]
        #[test]
        fn concurrent_clients_converge_after_partitions(clients in 2usize..7, edits in prop::collection::vec((0usize..24,0usize..12,proptest::prelude::any::<u32>()),1..80)) {
            let base=from_board(&BoardSnapshot::default(),"Test",None,"2026-10-03T00:00:00Z").unwrap();
            let initial=encode(&base);let docs:Vec<_>=(0..clients).map(|_|decode(&initial).unwrap()).collect();let mut updates=Vec::new();
            for (client,key,value) in edits {
                let doc=&docs[client%clients];let vector=doc.transact().state_vector();
                doc.get_or_insert_map("meta").insert(&mut doc.transact_mut(),format!("future{key}"),value);
                updates.push(doc.transact().encode_state_as_update_v1(&vector));
            }
            // Reverse delivery creates missing dependencies and real partitions.
            let mut server=decode(&initial).unwrap();
            let mut waiting:Vec<_>=updates.iter().rev().collect();
            while !waiting.is_empty() {
                let before=waiting.len();let mut missing=Vec::new();
                for update in waiting {match candidate(&server,update){Ok(next)=>server=next,Err(Error::Causal)=>missing.push(update),Err(error)=>panic!("{error}")}}
                prop_assert!(missing.len()<before,"missing dependencies must arrive after reconnect");waiting=missing;
            }
            let expected=server.get_or_insert_map("meta").to_json(&server.transact());
            let merged=encode(&server);
            for doc in docs {doc.transact_mut().apply_update(Update::decode_v2(&merged).unwrap()).unwrap();prop_assert_eq!(doc.get_or_insert_map("meta").to_json(&doc.transact()),expected.clone());crate::validate::document(&doc).unwrap();}
        }
    }
}
