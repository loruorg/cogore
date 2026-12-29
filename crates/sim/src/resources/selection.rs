//! Select resources only from a trusted level and its checked content pack.
use super::Resources;
use crate::SimError;
#[cfg(feature = "labs")]
use cogore_content::LabSpec;
use cogore_content::{CorePack, LevelSpec};
use std::sync::Arc;

fn invalid(message: &str) -> SimError {
    SimError::Invalid(message.into())
}

#[cfg(feature = "labs")]
fn is_queue_v2(level: &LevelSpec) -> bool {
    matches!(level.lab, Some(LabSpec::WorkQueueV2 { .. }))
}
#[cfg(not(feature = "labs"))]
fn is_queue_v2(_: &LevelSpec) -> bool {
    false
}

/// A Path level selects its checked Path source, catalog and prices.
#[cfg(feature = "labs")]
fn is_path(level: &LevelSpec) -> bool {
    matches!(level.lab, Some(LabSpec::Path { .. }))
}
#[cfg(not(feature = "labs"))]
fn is_path(_: &LevelSpec) -> bool {
    false
}

impl Resources {
    /// The fixed catalog serves ordinary levels. Only a V2 source can select
    /// the separate six-role catalog. A board cannot select its own resources.
    pub fn for_pack(pack: &CorePack, level: &LevelSpec) -> Result<Arc<Self>, SimError> {
        let prices = pack
            .prices
            .get(&level.price_table)
            .ok_or_else(|| invalid("The level price table is missing."))?;
        if prices.version != level.price_table || level.given.price_table != prices.version {
            return Err(invalid("The level price identity does not match."));
        }
        if is_queue_v2(level) {
            return Self::queue_pack(pack, level, prices);
        }
        if level.given.catalog_version != pack.catalog.version {
            return Err(invalid("The level catalog identity does not match."));
        }
        Ok(Arc::new(Self {
            catalog: pack.catalog.clone(),
            protocols: pack.protocols.clone(),
            network: pack.network.clone(),
            prices: prices.clone(),
        }))
    }

    #[cfg(feature = "labs")]
    fn queue_pack(
        pack: &CorePack,
        level: &LevelSpec,
        prices: &cogore_content::PriceTable,
    ) -> Result<Arc<Self>, SimError> {
        let selected = pack
            .work_queue_v2_catalog
            .as_ref()
            .ok_or_else(|| invalid("The V2 role catalog is missing."))?;
        if selected.version == pack.catalog.version {
            return Err(invalid("The V2 catalog needs a separate identity."));
        }
        Self::fixed_pack_base(pack)?;
        crate::session::ControlSession::from_work_queue_v2(
            level.clone(),
            prices.clone(),
            selected.clone(),
        )
        .map(|session| session.resources())
    }

    #[cfg(not(feature = "labs"))]
    fn queue_pack(
        _: &CorePack,
        _: &LevelSpec,
        _: &cogore_content::PriceTable,
    ) -> Result<Arc<Self>, SimError> {
        Err(invalid("V2 resources require the lab host."))
    }

    fn fixed_pack_base(pack: &CorePack) -> Result<(), SimError> {
        let base = Self::builtin();
        let actual = serde_json::to_vec(&(&pack.catalog, &pack.protocols, &pack.network))
            .map_err(|e| invalid(&e.to_string()))?;
        let expected = serde_json::to_vec(&(&base.catalog, &base.protocols, &base.network))
            .map_err(|e| invalid(&e.to_string()))?;
        if actual != expected {
            return Err(invalid(
                "The pack base differs from the fixed native resources.",
            ));
        }
        Ok(())
    }

    /// Check the whole mixed pack at process start. Unrelated routes cannot
    /// expose a malformed V2 pack before a queue request selects its source.
    pub fn validate_pack(pack: &CorePack) -> Result<(), SimError> {
        if pack.work_queue_v2_catalog.is_some() {
            Self::fixed_pack_base(pack)?;
        }
        let levels = pack
            .levels
            .values()
            .map(|built| &built.spec)
            .chain(pack.daily_reserve.values().map(|built| &built.spec))
            .chain(pack.challenges.values().flat_map(|challenge| {
                challenge
                    .spec
                    .stages
                    .iter()
                    .map(|stage| &stage.level)
                    .chain(challenge.stages.values().map(|built| &built.spec))
            }));
        let mut has_v2 = false;
        for level in levels {
            // The fixed pack resources do not serve a Path level.
            if is_path(level) {
                continue;
            }
            let is_v2 = is_queue_v2(level);
            has_v2 |= is_v2;
            if pack.work_queue_v2_catalog.is_some() || is_v2 {
                Self::for_pack(pack, level)?;
            }
        }
        if pack.work_queue_v2_catalog.is_some() && !has_v2 {
            return Err(invalid("The V2 catalog has no matching trusted level."));
        }
        Ok(())
    }
}
