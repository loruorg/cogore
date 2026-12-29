//! The extended block rule. The browser loader keeps the same rule in
//! `packages/sim/src/ext-blocks.ts`, and the WASM test compares the core
//! module with it on every content level.
use cogore_content::LevelSpec;
use cogore_sim::ext_blocks;

fn level(json: &str) -> LevelSpec {
    serde_json::from_str(json).unwrap()
}

#[test]
fn ordinary_and_board_only_levels_stay_in_the_core_module() {
    for json in [
        include_str!("../../../packages/content/levels/signal/signal-01.json"),
        // Route rules and deep health checks are board facts.
        include_str!("fixtures/engine-b/routing.json"),
        include_str!("fixtures/engine-d2/deep-health.json"),
    ] {
        assert!(ext_blocks(&level(json)).is_empty());
    }
}

#[test]
fn rarely_used_level_blocks_need_the_extended_module() {
    for (json, block) in [
        (include_str!("fixtures/engine-b/alerts.json"), "monitoring"),
        (include_str!("fixtures/engine-b/rollout.json"), "deploy"),
        (include_str!("fixtures/engine-b/config.json"), "deploy"),
        (include_str!("fixtures/engine-b/egress.json"), "destination"),
        (include_str!("fixtures/engine-c2/chat.json"), "llm"),
        (include_str!("fixtures/engine-c2/voice.json"), "voice"),
        (include_str!("fixtures/engine-c2/chain.json"), "chain"),
        (include_str!("fixtures/engine-c2/keys.json"), "e2e"),
        (include_str!("fixtures/engine-c2/pixel.json"), "client"),
        (include_str!("fixtures/engine-c2/stream.json"), "stream"),
        (include_str!("fixtures/engine-d2/bots.json"), "automated"),
        (include_str!("fixtures/engine-d2/corrupt.json"), "corrupt"),
        (include_str!("fixtures/engine-d2/sessions.json"), "sessions"),
        (
            include_str!("fixtures/engine-d2/late-labels.json"),
            "labels",
        ),
        (include_str!("fixtures/engine-d3/lake.json"), "table"),
        (include_str!("fixtures/engine-d3/topk.json"), "topK"),
        (include_str!("fixtures/engine-d3/ids.json"), "ids"),
        (include_str!("fixtures/engine-d3/claims.json"), "claims"),
    ] {
        assert!(ext_blocks(&level(json)).contains(&block), "{block}");
    }
}
