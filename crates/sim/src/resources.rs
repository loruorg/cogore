use std::sync::{Arc, OnceLock};

use cogore_content::{NetworkDefaults, PartCatalog, PriceTable, ProtocolTable};

#[path = "resources/catalog.rs"]
mod catalog;

#[path = "resources/selection.rs"]
mod selection;

#[derive(Debug, Clone)]
pub struct Resources {
    pub catalog: PartCatalog,
    pub protocols: ProtocolTable,
    pub network: NetworkDefaults,
    pub prices: PriceTable,
}

impl Resources {
    pub fn builtin() -> Arc<Self> {
        static DATA: OnceLock<Arc<Resources>> = OnceLock::new();
        Arc::clone(DATA.get_or_init(|| {
            let (catalog, protocols, network) =
                catalog::decode(include_bytes!(concat!(env!("OUT_DIR"), "/catalog.bin")));
            Arc::new(Self {
                catalog,
                protocols,
                network,
                prices: serde_json::from_str(include_str!(
                    "../../../packages/content/prices/2026-10.json"
                ))
                .expect("validated prices"),
            })
        }))
    }
}
