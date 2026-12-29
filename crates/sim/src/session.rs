//! Shared typed control input for the core and lazy lab hosts.
use crate::{BoardCheck, SimError, SimInput, SimOptions, board_check, resources::Resources};
use cogore_content::{
    BoardCheckpoint, BoardSnapshot, LabSpec, LevelSpec, ParValues, PlayerAnswer, PriceTable,
};
use std::sync::Arc;

#[derive(Default)]
struct RunOptions {
    seed: Option<String>,
    answer: Option<PlayerAnswer>,
    checkpoints: Vec<BoardCheckpoint>,
    lab: Option<LabSpec>,
    par: Option<ParValues>,
    options: SimOptions,
}
#[path = "session/run_options.rs"]
mod run_options;

fn invalid(error: impl std::fmt::Display) -> SimError {
    SimError::Invalid(error.to_string())
}

/// A control session has no tick state. Both hosts construct the same native input.
#[derive(Clone)]
pub struct ControlSession {
    level: LevelSpec,
    board: BoardSnapshot,
    data: Arc<Resources>,
}

impl ControlSession {
    /// Load trusted V2 content with its six queue role definitions. The caller
    /// must select these resources from the same checked content pack. Native
    /// report verification still binds the full resources and protected source.
    #[cfg(feature = "labs")]
    pub fn load_work_queue_v2(
        level: &str,
        prices: &str,
        catalog_json: &str,
    ) -> Result<Self, SimError> {
        queue_v2_loader::load(level, prices, catalog_json)
    }

    #[cfg(feature = "labs")]
    pub(crate) fn from_work_queue_v2(
        level: LevelSpec,
        prices: PriceTable,
        catalog: cogore_content::PartCatalog,
    ) -> Result<Self, SimError> {
        queue_v2_loader::from_typed(level, prices, catalog)
    }

    pub fn load(level: &str, prices: &str, catalog_version: &str) -> Result<Self, SimError> {
        let level: LevelSpec = serde_json::from_str(level).map_err(invalid)?;
        crate::ext::check(&level)?;
        let prices: PriceTable = serde_json::from_str(prices).map_err(invalid)?;
        if catalog_version != Resources::builtin().catalog.version {
            return Err(invalid("Unsupported catalog version."));
        }
        if level.price_table != prices.version {
            return Err(invalid("Price table does not match the level."));
        }
        let mut data = (*Resources::builtin()).clone();
        data.prices = prices;
        Ok(Self {
            board: level.given.clone(),
            level,
            data: Arc::new(data),
        })
    }

    pub fn level(&self) -> &LevelSpec {
        &self.level
    }

    pub fn prices(&self) -> &PriceTable {
        &self.data.prices
    }

    #[cfg(feature = "labs")]
    pub(crate) fn resources(&self) -> Arc<Resources> {
        Arc::clone(&self.data)
    }

    pub fn simulator(&self) -> crate::Simulator {
        crate::Simulator::from_resources(Arc::clone(&self.data))
    }

    pub fn set_board(&mut self, encoded: &str) -> Result<BoardCheck, SimError> {
        let board: BoardSnapshot = serde_json::from_str(encoded).map_err(invalid)?;
        let check = board_check::check(&self.level, &board, &self.data);
        self.board = board;
        Ok(check)
    }

    pub fn input(&self, encoded: &str) -> Result<SimInput, SimError> {
        let options: RunOptions = serde_json::from_str(encoded).map_err(invalid)?;
        if self.level.lab.is_none() && options.lab.is_some() {
            return Err(invalid("This level has no lab."));
        }
        let seed = match options.seed {
            Some(seed) => {
                let parsed: u64 = seed.parse().map_err(invalid)?;
                if parsed.to_string() != seed {
                    return Err(invalid("Seed is not a canonical decimal string."));
                }
                parsed
            }
            None => self.level.seed,
        };
        Ok(SimInput {
            level: self.level.clone(),
            board: self.board.clone(),
            seed,
            options: options.options,
            answer: options.answer,
            checkpoints: options.checkpoints,
            lab: options.lab,
            par: options.par,
        })
    }

    #[cfg(feature = "labs")]
    pub fn work_queue(
        &self,
        encoded: &str,
    ) -> Result<crate::labs::work_queue::WorkQueueSession, SimError> {
        crate::labs::work_queue::WorkQueueSession::open(&self.input(encoded)?, &self.data)
    }

    #[cfg(feature = "labs")]
    pub fn checked_work_queue(
        &self,
        encoded: &str,
    ) -> Result<crate::labs::checked_queue::CheckedQueueSession, SimError> {
        crate::labs::checked_queue::CheckedQueueSession::open(&self.input(encoded)?, &self.data)
    }

    #[cfg(feature = "labs")]
    pub fn run_lab(&self, encoded: &str) -> Result<crate::SimOutput, SimError> {
        crate::lab_report::run(&self.input(encoded)?, &self.data)
    }
}

#[cfg(feature = "labs")]
mod queue_v2_loader {
    use super::*;
    use cogore_content::{
        BehaviourKind, PartCatalog, PortDirection, PriceUnit, PropertySpec, Protocol,
        work_queue_v2::{WorkQueueActorRoleV2 as Role, WorkQueuePortV2, WorkQueueSpecV2},
    };
    use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
    use std::{collections::BTreeSet, fmt};

    // Input bounds do not claim a bound on the whole process. The source reader
    // retains its separate 2 MiB and depth 32 limits. Only catalog/prices use Scan.
    const LEVEL_BYTES: usize = 2 * 1024 * 1024 + 64 * 1024;
    const CATALOG_BYTES: usize = 64 * 1024;
    const PRICE_BYTES: usize = 256 * 1024;
    const ROLES: [Role; 6] = [
        Role::Producer,
        Role::Worker,
        Role::Inbox,
        Role::Dispatcher,
        Role::Store,
        Role::Timer,
    ];

    struct Scan(usize);
    impl<'de> DeserializeSeed<'de> for Scan {
        type Value = ();
        fn deserialize<D: de::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
            d.deserialize_any(self)
        }
    }
    impl<'de> Visitor<'de> for Scan {
        type Value = ();
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("bounded resource JSON with unique fields")
        }
        fn visit_bool<E: de::Error>(self, _: bool) -> Result<(), E> {
            Ok(())
        }
        fn visit_i64<E: de::Error>(self, _: i64) -> Result<(), E> {
            Ok(())
        }
        fn visit_u64<E: de::Error>(self, _: u64) -> Result<(), E> {
            Ok(())
        }
        fn visit_f64<E: de::Error>(self, _: f64) -> Result<(), E> {
            Ok(())
        }
        fn visit_str<E: de::Error>(self, _: &str) -> Result<(), E> {
            Ok(())
        }
        fn visit_unit<E: de::Error>(self) -> Result<(), E> {
            Ok(())
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<(), A::Error> {
            if self.0 >= 32 {
                return Err(de::Error::custom("Resource JSON depth exceeds 32."));
            }
            let mut count = 0;
            while a.next_element_seed(Scan(self.0 + 1))?.is_some() {
                count += 1;
                if count > 1024 {
                    return Err(de::Error::custom("Resource JSON container exceeds 1024."));
                }
            }
            Ok(())
        }
        fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<(), A::Error> {
            if self.0 >= 32 {
                return Err(de::Error::custom("Resource JSON depth exceeds 32."));
            }
            let mut keys = BTreeSet::new();
            while let Some(key) = a.next_key::<String>()? {
                if keys.len() == 1024 {
                    return Err(de::Error::custom("Resource JSON container exceeds 1024."));
                }
                if !keys.insert(key) {
                    return Err(de::Error::custom("Resource JSON field is repeated."));
                }
                a.next_value_seed(Scan(self.0 + 1))?;
            }
            Ok(())
        }
    }
    fn scan(raw: &str) -> Result<(), SimError> {
        let mut decoder = serde_json::Deserializer::from_str(raw);
        Scan(0).deserialize(&mut decoder).map_err(invalid)?;
        decoder.end().map_err(invalid)
    }
    fn require(ok: bool, message: &'static str) -> Result<(), SimError> {
        if ok { Ok(()) } else { Err(invalid(message)) }
    }

    fn catalog(
        source: &WorkQueueSpecV2,
        catalog: &PartCatalog,
        prices: &PriceTable,
    ) -> Result<(), SimError> {
        require(
            catalog.parts.len() == ROLES.len(),
            "Supply exactly the six V2 queue roles.",
        )?;
        for role in ROLES {
            let id = role.catalog_id();
            let spec = catalog
                .parts
                .get(id)
                .ok_or_else(|| invalid("A V2 role is missing."))?;
            require(
                spec.id == id && !Resources::builtin().catalog.parts.contains_key(id),
                "A V2 role ID is invalid or collides with a built-in part.",
            )?;
            require(
                spec.behaviour
                    == match role {
                        Role::Producer => BehaviourKind::Client,
                        Role::Inbox => BehaviourKind::Queue,
                        Role::Store => BehaviourKind::KvDb,
                        Role::Worker | Role::Dispatcher | Role::Timer => BehaviourKind::Service,
                    },
                "A V2 role has an invalid behavior.",
            )?;
            require(
                spec.price_item == id
                    && prices
                        .items
                        .get(id)
                        .is_some_and(|p| p.unit == PriceUnit::Month),
                "Each V2 role needs its matching monthly price item.",
            )?;
            let expected: BTreeSet<_> = WorkQueuePortV2::ALL
                .into_iter()
                .filter(|p| p.output_for(role).is_some())
                .collect();
            let mut found = BTreeSet::new();
            for port in &spec.ports {
                let id = WorkQueuePortV2::from_id(&port.id)
                    .ok_or_else(|| invalid("A V2 port is unknown."))?;
                let output = id
                    .output_for(role)
                    .ok_or_else(|| invalid("A V2 port belongs to another role."))?;
                require(
                    found.insert(id)
                        && port.protocols == [Protocol::Http2]
                        && port.dir
                            == if output {
                                PortDirection::Out
                            } else {
                                PortDirection::In
                            }
                        && (1..=64).contains(&port.max_links),
                    "A V2 port has an invalid direction, protocol, or bound.",
                )?;
            }
            require(found == expected, "A V2 role port is missing.")?;
            let settings: Vec<(&str, u64, u64, u64)> = match role {
                Role::Inbox => vec![
                    ("capacityJobs", source.defaults.inbox.capacity_jobs, 1, 256),
                    ("maxAttempts", source.defaults.inbox.max_attempts, 1, 16),
                ],
                Role::Dispatcher => vec![(
                    "visibilityTimeoutMs",
                    source.defaults.dispatcher.visibility_timeout_ms,
                    1,
                    60000,
                )],
                Role::Timer => vec![(
                    "retryDelayMs",
                    source.defaults.timer.retry_delay_ms,
                    0,
                    60000,
                )],
                _ => vec![],
            };
            require(
                spec.props.keys().all(|key| {
                    matches!(key.as_str(), "lat" | "lon")
                        || settings.iter().any(|(name, ..)| name == key)
                }),
                "A V2 role setting is unknown.",
            )?;
            for (key, expected, lower, upper) in settings {
                let Some(PropertySpec::Number {
                    default,
                    min,
                    max,
                    integer: true,
                    ..
                }) = spec.props.get(key)
                else {
                    return Err(invalid("A V2 role setting needs an integer schema."));
                };
                require(
                    [*default, *min, *max]
                        .into_iter()
                        .all(|v| v.is_finite() && !v.is_sign_negative() && v.fract() == 0.0)
                        && *default == expected as f64
                        && *min >= lower as f64
                        && *max <= upper as f64
                        && min <= default
                        && default <= max,
                    "A V2 role default or range does not match the source.",
                )?;
            }
            let mut defaults = Default::default();
            spec.fill_and_validate(&mut defaults).map_err(invalid)?;
        }
        Ok(())
    }

    pub(super) fn load(
        level: &str,
        prices: &str,
        catalog_json: &str,
    ) -> Result<ControlSession, SimError> {
        require(
            level.len() <= LEVEL_BYTES,
            "V2 level exceeds 2 MiB plus 64 KiB.",
        )?;
        require(
            catalog_json.len() <= CATALOG_BYTES,
            "V2 catalog exceeds 64 KiB.",
        )?;
        require(
            prices.len() <= PRICE_BYTES,
            "V2 price table exceeds 256 KiB.",
        )?;
        // Keep the original level/source bytes until the raw-aware lab reader.
        let level: LevelSpec = serde_json::from_str(level).map_err(invalid)?;
        let Some(LabSpec::WorkQueueV2 { source }) = level.lab.as_ref() else {
            return Err(invalid("This level has no V2 queue source."));
        };
        source.validate().map_err(invalid)?;
        scan(catalog_json)?;
        scan(prices)?;
        let selected: PartCatalog = serde_json::from_str(catalog_json).map_err(invalid)?;
        let prices: PriceTable = serde_json::from_str(prices).map_err(invalid)?;
        from_typed(level, prices, selected)
    }

    pub(super) fn from_typed(
        level: LevelSpec,
        prices: PriceTable,
        selected: PartCatalog,
    ) -> Result<ControlSession, SimError> {
        // Native packs are already typed from checked bytes. Keep the same
        // transport limits without a second lossy JSON number parse.
        require(
            serde_json::to_vec(&level).map_err(invalid)?.len() <= LEVEL_BYTES,
            "V2 level exceeds 2 MiB plus 64 KiB.",
        )?;
        let catalog_bytes = serde_json::to_string(&selected).map_err(invalid)?;
        let price_bytes = serde_json::to_string(&prices).map_err(invalid)?;
        require(
            catalog_bytes.len() <= CATALOG_BYTES,
            "V2 catalog exceeds 64 KiB.",
        )?;
        require(
            price_bytes.len() <= PRICE_BYTES,
            "V2 price table exceeds 256 KiB.",
        )?;
        // The scan discards numeric values. Preserve the supplied typed values
        // after checking the same container and depth limits as the WASM input.
        scan(&catalog_bytes)?;
        scan(&price_bytes)?;
        let Some(LabSpec::WorkQueueV2 { source }) = level.lab.as_ref() else {
            return Err(invalid("This level has no V2 queue source."));
        };
        source.validate().map_err(invalid)?;
        require(
            !selected.version.is_empty() && selected.version == level.given.catalog_version,
            "V2 catalog identity does not match the given board.",
        )?;
        require(
            !prices.version.is_empty()
                && level.price_table == prices.version
                && level.given.price_table == prices.version,
            "V2 price identity does not match the level and given board.",
        )?;
        require(
            prices.currency == "USD"
                && prices
                    .items
                    .values()
                    .all(|p| p.usd.is_finite() && !p.usd.is_sign_negative()),
            "V2 prices need finite nonnegative USD amounts.",
        )?;
        catalog(source, &selected, &prices)?;
        // The checked native pack uses this same fixed base and six-role overlay.
        // Hash all resources, including unused definitions, without projection.
        let mut data = (*Resources::builtin()).clone();
        data.catalog.version = selected.version;
        data.catalog.parts.extend(selected.parts);
        data.prices = prices;
        let session = ControlSession {
            board: level.given.clone(),
            level,
            data: Arc::new(data),
        };
        session.checked_work_queue("{}")?;
        Ok(session)
    }
}
