use crate::Error;
use cogore_content::is_valid_board_id;
use serde_json::Value;
use std::collections::BTreeSet;
use yrs::{Doc, Map, Out, ReadTxn, Transact, types::ToJson};
pub const MAX_NODES: usize = 500;
pub const MAX_LINKS: usize = 1_500;
pub const MAX_ROOM_PEERS: usize = 8;

pub fn document(doc: &Doc) -> Result<(), Error> {
    let txn = doc.transact();
    if txn.subdoc_guids().next().is_some() {
        return Err(Error::Invalid);
    }
    let meta = txn.get_map("meta").ok_or(Error::Invalid)?;
    let nodes = txn.get_map("nodes").ok_or(Error::Invalid)?;
    let links = txn.get_map("links").ok_or(Error::Invalid)?;
    let meta_value = json(&meta.to_json(&txn))?;
    if let Some(map) = meta_value.get("map") {
        serde_json::from_value::<cogore_content::BoardMap>(map.clone())
            .map_err(|_| Error::Invalid)?;
    }
    if meta_value["schema"].as_u64() != Some(1)
        || !text(&meta_value["title"], 200)
        || !text(&meta_value["seed"], 32)
        || !nullable_text(&meta_value["levelId"], 200)
        || !nullable_text(&meta_value["stageId"], 200)
    {
        return Err(Error::Invalid);
    }
    if nodes.len(&txn) as usize > MAX_NODES || links.len(&txn) as usize > MAX_LINKS {
        return Err(Error::Limit);
    }
    let mut ids = BTreeSet::new();
    for (id, node) in nodes.iter(&txn) {
        if !is_valid_board_id(id) || !ids.insert(id) {
            return Err(Error::Invalid);
        }
        let Out::YMap(map) = node else {
            return Err(Error::Invalid);
        };
        let value = json(&map.to_json(&txn))?;
        if !matches!(value["kind"].as_str(), Some("part" | "zone" | "note"))
            || !text(&value["type"], 128)
            || !number(&value["x"], -1e7, 1e7)
            || !number(&value["y"], -1e7, 1e7)
            || !(value["parent"].is_null() || board_id(&value["parent"]))
            || !value["locked"].is_boolean()
            || !text(&value["z"], 128)
            || value["v"].as_u64().is_none()
        {
            return Err(Error::Invalid);
        }
        for key in ["w", "h"] {
            if let Some(value) = value.get(key)
                && !number(value, 0., 1e7)
            {
                return Err(Error::Invalid);
            }
        }
        if !matches!(map.get(&txn, "props"), Some(Out::YMap(_)))
            || !matches!(map.get(&txn, "label"), Some(Out::YText(_)))
            || !text(&value["label"], 20_000)
        {
            return Err(Error::Invalid);
        }
        if let Some(sides) = value.get("portSides")
            && !sides.as_object().is_some_and(|values| {
                values
                    .values()
                    .all(|v| matches!(v.as_str(), Some("top" | "right" | "bottom" | "left")))
            })
        {
            return Err(Error::Invalid);
        }
        finite_tree(&value, 0)?;
    }
    for (id, link) in links.iter(&txn) {
        if !is_valid_board_id(id) || !ids.insert(id) {
            return Err(Error::Invalid);
        }
        let Out::YMap(map) = link else {
            return Err(Error::Invalid);
        };
        let value = json(&map.to_json(&txn))?;
        for endpoint in ["from", "to"] {
            if !board_id(&value[endpoint]["node"]) || !text(&value[endpoint]["port"], 128) {
                return Err(Error::Invalid);
            }
        }
        if !text(&value["protocol"], 64) {
            return Err(Error::Invalid);
        }
        for key in ["timeoutMs", "retries", "jitter", "lane"] {
            if let Some(value) = value.get(key)
                && !number(value, 0., 1e12)
            {
                return Err(Error::Invalid);
            }
        }
        for key in ["bandwidth", "latency"] {
            if let Some(v) = value.get(key)
                && v.as_str() != Some("auto")
                && !number(v, 0., 1e12)
            {
                return Err(Error::Invalid);
            }
        }
        if let Some(value) = value.get("loss")
            && !number(value, 0., 1.)
        {
            return Err(Error::Invalid);
        }
        for key in ["tls", "cut"] {
            if let Some(value) = value.get(key)
                && !value.is_boolean()
            {
                return Err(Error::Invalid);
            }
        }
        if let Some(points) = value.get("waypoints")
            && !points.as_array().is_some_and(|points| {
                points.len() <= 128
                    && points
                        .iter()
                        .all(|p| number(&p["x"], -1e7, 1e7) && number(&p["y"], -1e7, 1e7))
            })
        {
            return Err(Error::Invalid);
        }
        finite_tree(&value, 0)?;
    }
    drop(txn);
    let board = crate::document::simulation_snapshot(doc)?;
    cogore_content::validate_placement(&board).map_err(|_| Error::Invalid)?;
    Ok(())
}
fn json(any: &yrs::Any) -> Result<Value, Error> {
    let mut data = String::new();
    any.to_json(&mut data);
    serde_json::from_str(&data).map_err(|_| Error::Invalid)
}
fn text(v: &Value, max: usize) -> bool {
    v.as_str().is_some_and(|s| s.len() <= max)
}
fn board_id(v: &Value) -> bool {
    v.as_str().is_some_and(is_valid_board_id)
}
fn nullable_text(v: &Value, max: usize) -> bool {
    v.is_null() || text(v, max)
}
fn number(v: &Value, min: f64, max: f64) -> bool {
    v.as_f64()
        .is_some_and(|n| n.is_finite() && n >= min && n <= max)
}
fn finite_tree(v: &Value, depth: usize) -> Result<(), Error> {
    if depth > 32 {
        return Err(Error::Limit);
    }
    match v {
        Value::Array(a) => {
            for v in a {
                finite_tree(v, depth + 1)?
            }
        }
        Value::Object(o) => {
            for v in o.values() {
                finite_tree(v, depth + 1)?
            }
        }
        Value::Number(n) if !n.as_f64().is_some_and(f64::is_finite) => {
            return Err(Error::Invalid);
        }
        _ => {}
    }
    Ok(())
}
