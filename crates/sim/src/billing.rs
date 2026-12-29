#[cfg(feature = "replay-state")]
#[path = "replay_state/billing.rs"]
mod replay_state;
use crate::{
    board_check::{number, text},
    report::CostLine,
};
use cogore_content::{BehaviourKind, Part, PriceTable};

const MONTH_SECONDS: f64 = 30.0 * 24.0 * 3600.0;

#[derive(Clone, Debug, Default)]
pub(crate) struct Usage {
    pub requests: f64,
    pub reads: f64,
    pub response_bytes: f64,
    pub one_off_requests: f64,
    pub one_off_reads: f64,
    pub one_off_response_bytes: f64,
}

pub(crate) fn line(
    prices: &PriceTable,
    item: &str,
    part: &str,
    quantity: f64,
    unit: &str,
) -> CostLine {
    let price = prices.items.get(item).map_or(0.0, |price| price.usd);
    CostLine {
        item: item.into(),
        part_id: Some(part.into()),
        quantity,
        unit: unit.into(),
        unit_cost_usd: price,
        cost_usd_month: quantity * price,
    }
}

pub(crate) fn storage(part: &Part, prices: &PriceTable) -> Option<CostLine> {
    if !part.part_type.starts_with("store.") {
        return None;
    }
    let item =
        if text(&part.props, "tier", "standard") == "cold" || part.part_type.ends_with(".cold") {
            "storage.cold"
        } else {
            "storage.object"
        };
    Some(line(
        prices,
        item,
        &part.id,
        number(&part.props, "storageGb", number(&part.props, "diskGb", 0.0)),
        "GB-month",
    ))
}

pub(crate) fn billed_kind(kind: BehaviourKind, part: &Part) -> BehaviourKind {
    if kind == BehaviourKind::Queue && part.part_type != "queue.managed" {
        BehaviourKind::Service
    } else {
        kind
    }
}

pub(crate) fn quantities(
    kind: BehaviourKind,
    usage: &Usage,
    seconds: f64,
) -> [(&'static str, f64, &'static str); 3] {
    let month = MONTH_SECONDS / seconds.max(0.000_001);
    match kind {
        BehaviourKind::ObjectStore => [
            (
                "requests.object.read",
                (usage.reads * month + usage.one_off_reads) / 1000.0,
                "1000 requests",
            ),
            (
                "requests.object.write",
                ((usage.requests - usage.reads).max(0.0) * month
                    + (usage.one_off_requests - usage.one_off_reads).max(0.0))
                    / 1000.0,
                "1000 requests",
            ),
            (
                "egress.origin",
                (usage.response_bytes * month + usage.one_off_response_bytes) / 1e9,
                "GB",
            ),
        ],
        BehaviourKind::Cdn => [
            ("egress.cdn", usage.response_bytes * month / 1e9, "GB"),
            ("", 0.0, ""),
            ("", 0.0, ""),
        ],
        BehaviourKind::Queue => [
            (
                "requests.queue",
                (usage.requests * month + usage.one_off_requests) / 1e6,
                "1000000 requests",
            ),
            ("", 0.0, ""),
            ("", 0.0, ""),
        ],
        _ => [("", 0.0, ""), ("", 0.0, ""), ("", 0.0, "")],
    }
}

pub(crate) fn cost(kind: BehaviourKind, usage: &Usage, seconds: f64, prices: &PriceTable) -> f64 {
    quantities(kind, usage, seconds)
        .iter()
        .map(|(item, quantity, _)| {
            prices
                .items
                .get(*item)
                .map_or(0.0, |price| price.usd * quantity)
        })
        .sum()
}
