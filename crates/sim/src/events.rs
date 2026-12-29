use cogore_content::Event;

/// Wave event times are relative to their wave. Keep the event typed so this
/// control operation does not link a second JSON decoder into the engine.
pub(crate) fn in_wave(event: &Event, offset: f64) -> Event {
    let mut result = event.clone();
    let at = match &mut result {
        Event::Delete { at, .. }
        | Event::DataLoss { at, .. }
        | Event::Fail { at, .. }
        | Event::Recover { at, .. }
        | Event::Slow { at, .. }
        | Event::Partition { at, .. }
        | Event::Cut { at, .. }
        | Event::Heal { at, .. }
        | Event::LinkLatency { at, .. }
        | Event::Loss { at, .. }
        | Event::Spike { at, .. }
        | Event::HotKey { at, .. }
        | Event::GcPause { at, .. }
        | Event::NoisyNeighbor { at, .. }
        | Event::ClockSkew { at, .. }
        | Event::Deploy { at, .. }
        | Event::RegionOutage { at, .. }
        | Event::PriceChange { at, .. }
        | Event::ConfigChange { at, .. }
        | Event::Corrupt { at, .. }
        | Event::Compromise { at, .. } => at,
    };
    *at += offset;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_offset_keeps_every_event_payload() {
        let mut values: Vec<serde_json::Value> = serde_json::from_str(r#"[
            {"kind":"delete","part":"db","class":"reads","fraction":0.2},
            {"kind":"data_loss","part":"db"},
            {"kind":"fail","part":"api","zone":"west","duration":3.5},
            {"kind":"recover","part":"api","zone":"west"},
            {"kind":"slow","part":"api","factor":2.5,"duration":3.5},
            {"kind":"partition","a":"a","b":"b","duration":3.5},
            {"kind":"cut","connection":"wan","duration":3.5},
            {"kind":"heal","connection":"wan"},
            {"kind":"link_latency","connection":"wan","ms":200.1,"duration":3.5},
            {"kind":"loss","connection":"wan","p":0.15,"duration":3.5},
            {"kind":"spike","class":"reads","factor":2.5,"duration":3.5},
            {"kind":"hot_key","class":"reads","share":0.9,"duration":3.5},
            {"kind":"gc_pause","part":"api","ms":200.1},
            {"kind":"noisy_neighbor","host":"host","factor":2.5,"duration":3.5},
            {"kind":"clock_skew","part":"api","ms":-200.1},
            {"kind":"deploy","part":"api","mode":"canary","error_rate":0.15},
            {"kind":"region_outage","region":"eu-west","duration":3.5},
            {"kind":"price_change","item":"host","factor":2.5},
            {"kind":"config_change","part":"api","props":{"cpuMs":0.125,"index":true,"region":"eu-west"}},
            {"kind":"corrupt","part":"db","share":0.02},
            {"kind":"compromise","part":"api","rate":50}
        ]"#).unwrap();
        for value in &mut values {
            value["at"] = serde_json::json!(0.1);
            let event: Event = serde_json::from_value(value.clone()).unwrap();
            let mut expected = serde_json::to_value(&event).unwrap();
            expected["at"] = serde_json::json!(0.1 + 2.5);
            assert_eq!(
                serde_json::to_value(in_wave(&event, 2.5)).unwrap(),
                expected
            );
            assert_eq!(event.at(), 0.1, "the source event must stay unchanged");
        }
    }
}
