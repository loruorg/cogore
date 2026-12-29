use cogore_content::path::*;
use cogore_content::work_queue::*;
use cogore_content::*;
use cogore_content::{lab_scope, work_queue_v2 as queue_v2};
use std::{fs, path::PathBuf};
use ts_rs::TS;
mod valibot;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    if std::env::args().any(|arg| arg == "--validators-only") {
        return valibot::generate(&root);
    }
    let generated = root.join("packages/schema/generated");
    fs::create_dir_all(&generated)?;
    let mut types = String::from("// Generated from cogore-content. Run pnpm schema:generate.\n\n");
    let config = ts_rs::Config::default().with_large_int("number");
    macro_rules! emit { ($($kind:ty),* $(,)?) => { $(types.push_str("export "); types.push_str(&<$kind as TS>::decl(&config)); types.push_str("\n\n");)* }; }
    emit!(
        PropertyValue,
        BoardSnapshot,
        Part,
        ZoneType,
        Zone,
        MapProjection,
        BoardMap,
        Endpoint,
        AutoOrNumber,
        Auto,
        BackoffKind,
        Backoff,
        ConnectionPool,
        Direction,
        Grant,
        Connection,
        SimBoardFile,
        Protocol,
        BehaviourKind,
        PortDirection,
        Side,
        PortSpec,
        PropertySpec,
        Capacity,
        Latency,
        Memory,
        FailureModel,
        PartSpec,
        PartCatalog,
        Transport,
        PushModel,
        ProtocolSpec,
        ProtocolTable,
        Region,
        RegionId,
        Medium,
        GeoMode,
        PhysicsCatalog,
        MediumConstant,
        EthernetConstants,
        PlacementLengths,
        HardwareProfile,
        EthernetForward,
        StackMode,
        PcieGeneration,
        Precision,
        PrecisionRate,
        LatencyRange,
        NetworkDefaults,
        PriceItem,
        PriceUnit,
        PriceTable,
        LevelType,
        PlayerAnswer,
        BoardCheckpoint,
        World,
        Span,
        Unit,
        UnitFamily,
        Ps,
        ConceptId,
        ChapterId,
        CoreLevelId,
        CoreBossId,
        CoreBossSpec,
        CoreBossText,
        DepthWorldId,
        TaxonomyConcept,
        ConceptTaxonomy,
        CoreUnlockPolicy,
        DepthUnlockPolicy,
        CoreCompletionPolicy,
        CoreUnlock,
        CoreChapter,
        CorePath,
        CoreProgress,
        LevelSpec,
        TuneControls,
        ReplicaTiming,
        IsolationRule,
        IsolationResource,
        TuneConnectionField,
        TimeSpec,
        Traffic,
        TrafficClass,
        LabelSpec,
        LabelCosts,
        LabelDrift,
        LabelShift,
        LabelFeedback,
        LabelRetrieval,
        LabelSemanticCache,
        LabelLlm,
        LabelDelay,
        LabelPoint,
        SessionSpec,
        LlmSpec,
        VoiceSpec,
        BargeIn,
        ChainSpec,
        FeeMarket,
        FeePoint,
        ReorgSpec,
        CustodySpec,
        PriceFeedSpec,
        FeedFault,
        E2eSpec,
        PrekeySpec,
        ClientSpec,
        ScrollSpec,
        ConflationSpec,
        StreamSpec,
        LateShare,
        BadBatch,
        TableSpec,
        TopKSpec,
        IdSpec,
        ClaimSpec,
        RegionRtt,
        MonitoringSpec,
        AlertMetric,
        AlertRule,
        Incident,
        ProbeSpec,
        RolloutSpec,
        JobSpec,
        SagaSpec,
        SagaStep,
        QuerySpec,
        QueryKind,
        RetentionSpec,
        KeyDistribution,
        Curve,
        Rate,
        RatePoint,
        Limits,
        LinkLock,
        LinkLockProp,
        HostLimits,
        FixedHost,
        CpuClass,
        Metric,
        Target,
        ParBound,
        Par,
        StarObjective,
        Stars,
        BoardReference,
        Event,
        DeployKind,
        EstimatePuzzle,
        WorkedStep,
        Operation,
        OrderPuzzle,
        ChoosePuzzle,
        ChoiceOutcome,
        SurviveSpec,
        Wave,
        LabSpec,
        Isolation,
        TransactionInvariant,
        Transaction,
        TransactionOperation,
        ScheduledOperation,
        RaftNode,
        ClockMode,
        ClockNode,
        ClockWrite,
        ChallengeSpec,
        ChallengeStage,
        BurnIn,
        LevelText,
        ChallengeText,
        ConceptSpec,
        ConceptNumber,
        MiniBoard,
        InteractiveControl,
        ConceptText,
        ComparisonSpec,
        ComparisonCase,
        ComparisonText,
        CodeDifficulty,
        CodeRubricId,
        CodeProblem,
        CodeStage,
        CodeWriteup,
        CodeEntity,
        CodeRubricItem,
        CodeRubricSignals,
        BoardRun,
        RunTarget,
        BoardPair,
        Locale,
        PackManifest,
        PackAsset,
        PathCapability,
        PathModuleAssets,
        PathGradeModuleAssets,
        PathPackResources,
        CorePack,
        BuiltLevel,
        ParValues,
        BuiltChallenge,
        BuiltBoss,
        LocalePack
    );
    emit!(
        PathId,
        ProfileId,
        PhysicsVersion,
        PhysicsHash,
        Count64,
        PathKind,
        StackDirection,
        ComparisonMetric,
        PhysicsBinding,
        PathSpec,
        Position,
        PathNode,
        NodeDevice,
        QueueLimit,
        PathResource,
        PathSegment,
        DelayAction,
        PathRoute,
        PathSet,
        RouteBinding,
        PathDistance,
        PathGeometry,
        MessageSize,
        PathWorkload,
        BurstSource,
        CollectiveEdge,
        RingKind,
        TreeKind,
        HierarchicalKind,
        RingLinks,
        TreeLinks,
        LocalGroup,
        HierarchicalLinks,
        CollectiveLinks,
        AllReduceSpec,
        RingCollective,
        PipelineStage,
        StageOutput,
        StageCompute,
        PathControl,
        ProfileTarget,
        PathSelection,
        ControlValue,
        PathComparison,
        SweepKind,
        DistanceSweep,
        PathScenario,
        ScenarioRounds,
        FailoverSlot,
        CheckpointMode,
        TrainingCollective,
        TrainingLayout,
        CheckpointSpec,
        TrainingSpec,
        CollectiveGroup,
        PipelineSchedule,
        CacheLineSpec,
        CacheWriter,
        CacheLayout,
        CachePlacement,
        QuorumSpec,
        QuorumClient,
        WorkQueueId,
        WorkQueueKind,
        ReservationMode,
        CompletionMode,
        WorkQueueSettings,
        WorkQueueSelection,
        WorkQueueRange,
        WorkQueuePolicy,
        WorkQueueBindings,
        WorkQueueAction,
        WorkQueueOperation,
        WorkQueueExpected,
        WorkQueueSpec,
        lab_scope::LabPartScope,
        queue_v2::WorkQueueActorRoleV2,
        queue_v2::WorkQueuePortV2,
        queue_v2::WorkQueueMessageKindV2,
        queue_v2::WorkQueueInboxSettingsV2,
        queue_v2::WorkQueueDispatcherSettingsV2,
        queue_v2::WorkQueueTimerSettingsV2,
        queue_v2::WorkQueueNodeSettingsV2,
        queue_v2::WorkQueueNodeSelectionV2,
        queue_v2::WorkQueueRouteV2,
        queue_v2::WorkQueueSelectionV2,
        queue_v2::WorkQueueReceiptV2,
        queue_v2::WorkQueueDefaultsV2,
        queue_v2::WorkQueueTopologyPolicyV2,
        queue_v2::WorkQueueSpecV2,
    );
    types.push_str("export type Properties = { [key: string]: PropertyValue };\n");
    types.push_str("export const LAB_ONLY_PARTS = ");
    types.push_str(&serde_json::to_string_pretty(&lab_scope::LAB_ONLY_PARTS)?);
    types.push_str(" as const;\n");
    let roles: Vec<_> = lab_scope::LAB_ONLY_PARTS
        .iter()
        .filter_map(|(id, _)| queue_v2::WorkQueueActorRoleV2::from_catalog_id(id))
        .collect();
    let mut routes = Vec::new();
    for &from_role in &roles {
        for from_port in queue_v2::WorkQueuePortV2::ALL {
            for &to_role in &roles {
                for to_port in queue_v2::WorkQueuePortV2::ALL {
                    if queue_v2::work_queue_route_kind_v2(from_role, from_port, to_role, to_port)
                        .is_some()
                    {
                        routes.push([
                            from_role.catalog_id(),
                            from_port.id(),
                            to_role.catalog_id(),
                            to_port.id(),
                        ]);
                    }
                }
            }
        }
    }
    types.push_str("export const WORK_QUEUE_ROUTES_V2 = ");
    types.push_str(&serde_json::to_string_pretty(&routes)?);
    types.push_str(" as const;\n");
    // ts-rs can leave spaces on blank documentation lines.
    let mut types = types
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n");
    types.push('\n');
    fs::write(generated.join("content.ts"), types)?;
    macro_rules! schema {
        ($kind:ty, $path:expr) => {
            fs::write(
                root.join($path),
                serde_json::to_string_pretty(&schemars::schema_for!($kind))? + "\n",
            )?;
        };
    }
    schema!(LevelSpec, "packages/schema/generated/level.schema.json");
    schema!(
        PlayerAnswer,
        "packages/schema/generated/player-answer.schema.json"
    );
    schema!(
        BoardCheckpoint,
        "packages/schema/generated/board-checkpoint.schema.json"
    );
    schema!(BoardSnapshot, "packages/schema/generated/board.schema.json");
    schema!(BoardMap, "packages/schema/generated/board-map.schema.json");
    schema!(PathSpec, "packages/schema/generated/path-spec.schema.json");
    schema!(
        WorkQueueSpec,
        "packages/schema/generated/work-queue-spec.schema.json"
    );
    schema!(
        WorkQueueSelection,
        "packages/schema/generated/work-queue-selection.schema.json"
    );
    schema!(
        queue_v2::WorkQueueSpecV2,
        "packages/schema/generated/work-queue-v2-spec.schema.json"
    );
    schema!(
        queue_v2::WorkQueueSelectionV2,
        "packages/schema/generated/work-queue-v2-selection.schema.json"
    );
    schema!(
        lab_scope::LabPartScope,
        "packages/schema/generated/lab-part-scope.schema.json"
    );
    schema!(
        PathSelection,
        "packages/schema/generated/path-selection.schema.json"
    );
    schema!(
        PhysicsCatalog,
        "packages/content/catalog/schema/physics.schema.json"
    );
    schema!(Unit, "packages/schema/generated/unit.schema.json");
    schema!(
        UnitFamily,
        "packages/schema/generated/unit-family.schema.json"
    );
    schema!(Ps, "packages/schema/generated/picoseconds.schema.json");
    schema!(
        ConceptTaxonomy,
        "packages/schema/generated/taxonomy.schema.json"
    );
    schema!(CorePath, "packages/schema/generated/core-path.schema.json");
    schema!(
        CoreBossSpec,
        "packages/schema/generated/core-boss.schema.json"
    );
    schema!(
        CoreBossText,
        "packages/schema/generated/core-boss-text.schema.json"
    );
    schema!(
        CoreProgress,
        "packages/schema/generated/core-progress.schema.json"
    );
    schema!(
        ChallengeSpec,
        "packages/schema/generated/challenge.schema.json"
    );
    schema!(
        LevelText,
        "packages/schema/generated/level-text.schema.json"
    );
    schema!(
        CodeProblem,
        "packages/schema/generated/code-problem.schema.json"
    );
    schema!(CorePack, "packages/schema/generated/core-pack.schema.json");
    schema!(
        LocalePack,
        "packages/schema/generated/locale-pack.schema.json"
    );
    schema!(
        PackManifest,
        "packages/schema/generated/manifest.schema.json"
    );
    schema!(
        PathPackResources,
        "packages/schema/generated/path-pack-resources.schema.json"
    );
    schema!(PartSpec, "packages/content/catalog/schema/part.schema.json");
    schema!(
        ProtocolTable,
        "packages/content/catalog/schema/protocols.schema.json"
    );
    schema!(
        NetworkDefaults,
        "packages/content/catalog/schema/network.schema.json"
    );
    schema!(
        PriceTable,
        "packages/content/catalog/schema/prices.schema.json"
    );
    let mut catalog = PartCatalog {
        version: "1".into(),
        ..Default::default()
    };
    for entry in fs::read_dir(root.join("packages/content/catalog/parts"))? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            let part: PartSpec = serde_json::from_slice(&fs::read(path)?)?;
            catalog.parts.insert(part.id.clone(), part);
        }
    }
    let input: BoardSnapshot = serde_json::from_value(serde_json::json!({
        "parts": [
            { "id": "z-service", "type": "svc.api.fast", "x": -1.2345675, "y": 0, "props": { "workerPool": 16, "cpuMs": 0.3 } },
            { "id": "a-client", "type": "client.web", "x": -0.0000005, "y": 1.0000004, "props": {} }
        ],
        "connections": [{ "id": "c-link", "from": { "node": "a-client", "port": "out" }, "to": { "node": "z-service", "port": "in" }, "protocol": "http2" }]
    }))?;
    let defaults: std::collections::BTreeMap<_, _> = ["client.web", "svc.api.fast"]
        .into_iter()
        .map(|id| {
            (
                id,
                catalog.parts[id]
                    .props
                    .iter()
                    .map(|(name, spec)| (name.clone(), spec.default_value()))
                    .collect::<Properties>(),
            )
        })
        .collect();
    let fixture = serde_json::json!({ "input": input, "defaults": defaults, "expected": canonical_json(&input, &catalog)? });
    fs::write(
        generated.join("canonical-board.fixture.json"),
        serde_json::to_string_pretty(&fixture)? + "\n",
    )?;
    if !std::env::args().any(|arg| arg == "--types-only") {
        valibot::generate(&root)?;
    }
    println!(
        "Generated {} contract types and the canonical board fixture.",
        99
    );
    Ok(())
}
