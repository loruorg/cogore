//! Bounded, immutable fallback cards. Startup does not block auth or readiness.
use cogore_render::card::CardInput;
use std::{collections::BTreeSet, sync::Arc};
use tokio::sync::Mutex;

#[derive(Clone)]
pub struct Cards {
    pub worker: cogore_worker::Worker,
    pending: Arc<Mutex<BTreeSet<String>>>,
    ready: Arc<Mutex<BTreeSet<String>>>,
}
impl Cards {
    pub fn new(worker: cogore_worker::Worker) -> Self {
        Self {
            worker,
            pending: Arc::default(),
            ready: Arc::default(),
        }
    }
    /// A failed preparation can be retried. At most 16 tasks and 512 cache entries exist.
    pub async fn fallback(&self, card: CardInput) -> Option<String> {
        let key = card.key().ok()?;
        if self.ready.lock().await.contains(&key) {
            return Some(key);
        }
        let mut pending = self.pending.lock().await;
        if pending.len() >= 16 || !pending.insert(key.clone()) {
            return None;
        }
        let this = self.clone();
        tokio::spawn(async move {
            if this.worker.store_card(card).await.is_ok() {
                let mut ready = this.ready.lock().await;
                if ready.len() >= 512 {
                    ready.pop_first();
                }
                ready.insert(key.clone());
            }
            this.pending.lock().await.remove(&key);
        });
        None
    }
    pub fn warm(
        &self,
        pack: Option<&cogore_content::CorePack>,
        texts: &std::collections::BTreeMap<cogore_content::Locale, cogore_content::LocalePack>,
    ) {
        let Some(pack) = pack else {
            return;
        };
        let mut cards = vec![CardInput {
            kind: "board".into(),
            board: Default::default(),
            catalog: pack.catalog.clone(),
            title: "Cogore sandbox".into(),
            result_line: String::new(),
            theme: "oxblood".into(),
            locale: cogore_content::Locale::En,
            part_labels: None,
        }];
        for (id, level) in pack.levels.iter().take(8) {
            cards.push(CardInput {
                kind: "level".into(),
                board: level.spec.given.clone(),
                catalog: pack.catalog.clone(),
                title: texts
                    .get(&cogore_content::Locale::En)
                    .and_then(|text| text.levels.get(id))
                    .map(|text| text.title.clone())
                    .unwrap_or_else(|| "Cogore level".into()),
                result_line: String::new(),
                theme: "oxblood".into(),
                locale: cogore_content::Locale::En,
                part_labels: None,
            });
        }
        let this = self.clone();
        tokio::spawn(async move {
            for card in cards {
                this.fallback(card).await;
            }
        });
    }
}
