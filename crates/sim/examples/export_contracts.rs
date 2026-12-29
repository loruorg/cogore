use std::{fs, path::PathBuf};

use cogore_sim::{
    labs::{checked_queue, work_queue::*, work_queue_v2 as queue_v2},
    report::*,
    *,
};
use ts_rs::TS;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/schema/generated");
    fs::create_dir_all(&root)?;
    let config = ts_rs::Config::default();
    let mut types = String::from(
        "// Generated from cogore-sim. Run cargo run -p cogore-sim --example export_contracts.\nimport type { BoardCheckpoint, BoardSnapshot, LabSpec, LevelSpec, Metric, ParValues, PlayerAnswer, WorkQueueId, WorkQueueSettings, WorkQueueActorRoleV2, WorkQueueReceiptV2 } from '../src/index';\n\n",
    );
    macro_rules! emit {
        ($($kind:ty),* $(,)?) => { $(
            types.push_str("export ");
            types.push_str(&<$kind as TS>::decl(&config));
            types.push_str("\n\n");
        )* };
    }
    emit!(
        TestReport,
        TargetResult,
        LimitResult,
        LimitKind,
        CostLine,
        Correctness,
        ClassReport,
        Bottleneck,
        CauseStep,
        CauseParam,
        Verdict,
        ReportDifference,
        SimInput,
        SimOptions,
        VisualBudget,
        SimOutput,
        SimOutputSummary,
        TimelineMetadata,
        Timeline,
        FrameSnapshot,
        PartGauge,
        PartState,
        ConnectionGauge,
        ClassGauge,
        VisualStream,
        PulseSpawn,
        PulseOutcome,
        PulseKind,
        PulseDirection,
        StreamDensity,
        BoardCheck,
        BoardIssue,
        IssueSeverity,
        LabKind,
        LabResult,
        LabStep,
        LabValue,
        LabAnomaly,
        LabAnomalyKind,
        LabMetrics,
    );
    let queue_config = config.with_large_int("number");
    macro_rules! emit_queue {
        ($($kind:ty),* $(,)?) => { $(
            types.push_str("export ");
            types.push_str(&<$kind as TS>::decl(&queue_config));
            types.push_str("\n\n");
        )* };
    }
    emit_queue!(
        WorkQueueModelVersion,
        WorkQueueRunStatus,
        WorkQueueReceipt,
        WorkQueueJobState,
        WorkQueueJobResult,
        WorkQueueRejection,
        WorkQueueCandidate,
        WorkQueueCallState,
        WorkQueueCallResult,
        WorkQueueWorkerResult,
        WorkQueueMetrics,
        WorkQueueEventAction,
        WorkQueueEvent,
        WorkQueueOutcome,
        WorkQueueViolation,
        WorkQueueTrace,
        WorkQueueResult,
        WorkQueueView,
        queue_v2::WorkQueueModelVersionV2,
        queue_v2::WorkQueueStopV2,
        queue_v2::WorkQueueWitnessV2,
        queue_v2::WorkQueueOutcomeV2,
        queue_v2::WorkQueueRowStateV2,
        queue_v2::WorkQueueCommandV2,
        queue_v2::WorkQueueCloseReasonV2,
        queue_v2::WorkQueueClosureViewV2,
        queue_v2::WorkQueueWireRowV2,
        queue_v2::WorkQueueWireEventV2,
        queue_v2::WorkQueueWireTimerV2,
        queue_v2::WorkQueueWireNodeV2,
        queue_v2::WorkQueueWireResultV2,
        queue_v2::WorkQueueViewV2,
        checked_queue::WorkQueueAnyView,
    );
    let types = types
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(root.join("sim.ts"), format!("{}\n", types.trim_end()))?;
    fs::write(
        root.join("sim-input.schema.json"),
        serde_json::to_string_pretty(&schemars::schema_for!(SimInput))?,
    )?;
    fs::write(
        root.join("sim-output.schema.json"),
        serde_json::to_string_pretty(&schemars::schema_for!(SimOutput))?,
    )?;
    fs::write(
        root.join("sim-output-summary.schema.json"),
        serde_json::to_string_pretty(&schemars::schema_for!(SimOutputSummary))?,
    )?;
    fs::write(
        root.join("test-report.schema.json"),
        serde_json::to_string_pretty(&schemars::schema_for!(TestReport))?,
    )?;
    fs::write(
        root.join("lab-result.schema.json"),
        serde_json::to_string_pretty(&schemars::schema_for!(LabResult))?,
    )?;
    fs::write(
        root.join("work-queue-view.schema.json"),
        serde_json::to_string_pretty(&schemars::schema_for!(WorkQueueView))?,
    )?;
    fs::write(
        root.join("work-queue-v2-view.schema.json"),
        serde_json::to_string_pretty(&schemars::schema_for!(queue_v2::WorkQueueViewV2))?,
    )?;
    fs::write(
        root.join("work-queue-any-view.schema.json"),
        serde_json::to_string_pretty(&schemars::schema_for!(checked_queue::WorkQueueAnyView))?,
    )?;
    export_canonical_edge_fixture(&root)?;
    export_visual_packet_fixture(&root)?;
    Ok(())
}

fn export_canonical_edge_fixture(root: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    use cogore_content::{
        BoardSnapshot, PartCatalog, PartSpec, Properties, PropertySpec, canonical_json,
    };
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/content/catalog/parts/svc.api.fast.json");
    let mut part: PartSpec = serde_json::from_slice(&fs::read(source)?)?;
    part.id = "contract.test".into();
    part.props.clear();
    for (key, value) in [
        ("2", 2.0),
        ("10", 10.0),
        ("\u{e000}", 1.0),
        ("\u{10000}", 2.0),
    ] {
        part.props.insert(
            key.into(),
            PropertySpec::Number {
                default: value,
                min: 0.0,
                max: 10.0,
                integer: false,
                editable: true,
                unit: None,
            },
        );
    }
    part.props.insert(
        "__proto__".into(),
        PropertySpec::String {
            default: "retained".into(),
            values: vec![],
            editable: true,
        },
    );
    let defaults: std::collections::BTreeMap<_, _> = [(
        part.id.clone(),
        part.props
            .iter()
            .map(|(name, spec)| (name.clone(), spec.default_value()))
            .collect::<Properties>(),
    )]
    .into();
    let catalog = PartCatalog {
        version: "1".into(),
        parts: [(part.id.clone(), part)].into(),
    };
    let input: BoardSnapshot = serde_json::from_value(serde_json::json!({
        "parts": [
            { "id": "part-z", "type": "contract.test", "x": 1_000_000_000_000.0, "props": {} },
            { "id": "part-a", "type": "contract.test", "x": 0.000001, "props": {} }
        ]
    }))?;
    let fixture = serde_json::json!({ "input": input, "defaults": defaults, "expected": canonical_json(&input, &catalog)? });
    fs::write(
        root.join("canonical-edge.fixture.json"),
        serde_json::to_string_pretty(&fixture)?,
    )?;
    Ok(())
}

fn export_visual_packet_fixture(root: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    use cogore_sim::visual::packet::{PacketMeta, PacketWriter};
    let frame = FrameSnapshot {
        tick: 12,
        parts: vec![PartGauge::default(); 2],
        connections: vec![ConnectionGauge {
            latency_log2: gauge::encode_latency_ns(80.0)?,
            ..Default::default()
        }],
        classes: vec![ClassGauge::default(); 2],
        cost_usd_month: 16.0,
        ..Default::default()
    };
    let visual = VisualStream {
        pulses: vec![
            PulseSpawn {
                connection: 0,
                tick: 12,
                t0: 1_000_000_000.25,
                speed: 10.0,
                class: 1,
                size: 16,
                outcome: PulseOutcome::Retry,
                kind: PulseKind::Write,
                turn: 255,
                dir: PulseDirection::Response,
                flags: 1,
                relaunch_at: Some(1_000_000_002.0),
                replica_lag_ms: None,
            },
            PulseSpawn {
                connection: 0,
                tick: 12,
                t0: 1_000_000_000.5,
                speed: 5.0,
                class: 0,
                size: 16,
                outcome: PulseOutcome::Ok,
                kind: PulseKind::Event,
                turn: 0,
                dir: PulseDirection::Request,
                flags: 2,
                relaunch_at: None,
                replica_lag_ms: Some(500.0),
            },
        ],
        densities: vec![StreamDensity {
            tick: 12,
            connection: 0,
            class: 0,
            density: 128,
            outcome: PulseOutcome::Ok,
            kind: PulseKind::Stream,
            dir: PulseDirection::Request,
            rate: 5000.0,
            flags: 0,
        }],
    };
    let mut writer = PacketWriter::new();
    let bytes = writer.write(
        PacketMeta {
            epoch: 7,
            sequence: 9,
            layout_revision: 2,
            first_tick: 10,
            simulation_time: 1_000_000_000.0,
            complete: false,
            overflow: false,
        },
        &frame,
        &visual,
    )?;
    let value = serde_json::json!({ "bytes": bytes, "layout": { "type": "layout", "epoch": 7, "revision": 2, "partIds": ["source", "replica"], "connectionIds": ["replication"], "classIds": ["events", "writes"], "targets": [] } });
    fs::write(
        root.join("visual-packet.fixture.json"),
        serde_json::to_string_pretty(&value)?,
    )?;
    Ok(())
}
