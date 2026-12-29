//! Real local HTTP, native simulation, Postgres and Redis checks for queue V2.
#![cfg(feature = "integration-tests")]

#[path = "support/work_queue_v2_api.rs"]
mod support;

use cogore_content::board::PropertyValue;
use futures_util::FutureExt;
use serde_json::{Value, json};
use sqlx::Row;
use std::{panic::AssertUnwindSafe, sync::Arc};
use support::{Fixture, board, native_input, serve, status};
use uuid::Uuid;

macro_rules! scenario {
    ($name:ident, $f:ident, $body:block) => {
        #[tokio::test]
        async fn $name() {
            let fixture = Fixture::new().await;
            let $f = &fixture;
            let result = AssertUnwindSafe(async $body).catch_unwind().await;
            fixture.close().await;
            if let Err(error) = result {
                std::panic::resume_unwind(error);
            }
        }
    };
}

fn setting(board: &mut cogore_content::BoardSnapshot, role: &str, name: &str, value: f64) {
    let part = board
        .parts
        .iter_mut()
        .find(|part| part.part_type == role)
        .unwrap();
    part.props.insert(name.into(), PropertyValue::Number(value));
}

scenario!(both_graphs_complete_six_stages_and_exact_final_replay, f, {
    for name in ["ref", "alt"] {
        let owner = f.actor().await;
        let attempt = Uuid::now_v7();
        let selected = board(name);
        assert!(
            status(
                f.request("GET", "/v1/me/challenges/work-queue", Some(&owner))
                    .send()
                    .await
                    .unwrap(),
                200
            )
            .await
            .is_null()
        );
        for (index, stage) in f.pack().challenges["work-queue"]
            .spec
            .stages
            .iter()
            .enumerate()
        {
            let body = f.input(&stage.id, selected.clone(), 0);
            assert!(body.client_report.pass);
            let response = status(
                f.submit(&owner, attempt, &stage.id, &body)
                    .send()
                    .await
                    .unwrap(),
                201,
            )
            .await;
            f.assert_saved(&owner, attempt, &body, &response).await;
            let progress = f.progress(&owner, attempt).await;
            assert_eq!(progress["nextStage"], index + 1);
            assert_eq!(progress["stages"][index]["runId"], response["id"]);
            assert!(progress["finalResult"].is_null());
        }
        let body = f.input("burn-in", selected, 0);
        assert!(body.client_report.pass);
        let response = status(
            f.submit(&owner, attempt, "final", &body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        f.assert_saved(&owner, attempt, &body, &response).await;
        let progress = f.progress(&owner, attempt).await;
        assert_eq!(progress["nextStage"], 6);
        assert_eq!(progress["finalResult"]["runId"], response["id"]);
        assert_eq!(progress["finalResult"]["passed"], true);
        f.no_campaign_effects(owner.user).await;
    }
    assert_eq!(f.count("runs").await, 14);
    assert_eq!(f.count("challenge_stage_results").await, 12);
    assert_eq!(f.count("challenge_final_results").await, 2);
});

scenario!(each_naive_graph_is_verified_but_cannot_advance, f, {
    let owner = f.actor().await;
    let attempt = Uuid::now_v7();
    for (index, stage) in f.pack().challenges["work-queue"]
        .spec
        .stages
        .iter()
        .enumerate()
    {
        let body = f.input(&stage.id, board(&format!("{}.naive", stage.id)), 0);
        assert!(!body.client_report.pass, "{} must fail natively", stage.id);
        let response = status(
            f.submit(&owner, attempt, &format!("naive-{}", stage.id), &body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        f.assert_saved(&owner, attempt, &body, &response).await;
        assert_eq!(f.progress(&owner, attempt).await["nextStage"], index);
        let body = f.input(&stage.id, board("ref"), 0);
        status(
            f.submit(&owner, attempt, &format!("pass-{}", stage.id), &body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
    }
    assert_eq!(f.count("runs").await, 12);
    assert_eq!(f.count("challenge_stage_results").await, 6);
});

scenario!(forged_report_is_recomputed_saved_and_never_advances, f, {
    let owner = f.actor().await;
    let attempt = Uuid::now_v7();
    let actual = f.input("s1", board("s1.naive"), 0);
    assert!(!actual.client_report.pass);
    let mut forged = actual.clone();
    forged.client_report = f.input("s1", board("ref"), 0).client_report;
    let rejected = status(
        f.submit(&owner, attempt, "forged", &forged)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    assert_eq!(f.progress(&owner, attempt).await["nextStage"], 0);
    let saved = sqlx::query("SELECT verified,report,client_report FROM runs WHERE user_id=$1")
        .bind(owner.user)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert!(!saved.get::<bool, _>("verified"));
    assert_eq!(
        saved.get::<Value, _>("report"),
        serde_json::to_value(actual.client_report).unwrap()
    );
    assert_eq!(
        saved.get::<Value, _>("client_report"),
        serde_json::to_value(&forged.client_report).unwrap()
    );
    assert_eq!(
        status(
            f.submit(&owner, attempt, "forged", &forged)
                .send()
                .await
                .unwrap(),
            409
        )
        .await,
        rejected
    );
    assert_eq!(f.count("runs").await, 1);
    assert_eq!(f.count("challenge_stage_results").await, 0);
});

scenario!(source_seed_version_and_stage_overrides_are_rejected, f, {
    let owner = f.actor().await;
    let attempt = Uuid::now_v7();
    let valid = f.input("s1", board("ref"), 0);
    let mut changed = valid.clone();
    changed.lab = f.pack().challenges["work-queue"].stages["s1"]
        .spec
        .lab
        .clone();
    status(
        f.submit(&owner, attempt, "source", &changed)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let mut changed = valid.clone();
    changed.seed += 1;
    status(
        f.submit(&owner, attempt, "seed", &changed)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let mut changed = valid.clone();
    changed.client_report.sim_version = "old-sim".into();
    status(
        f.submit(&owner, attempt, "sim", &changed)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    status(
        f.request("POST", "/v1/runs", Some(&owner))
            .header("Challenge-Attempt", attempt.to_string())
            .header("Idempotency-Key", "content")
            .header("Content-Version", "old-content")
            .json(&valid)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    for stage in ["s2", "burn-in"] {
        let body = f.input(stage, board("ref"), 0);
        status(
            f.submit(&owner, attempt, stage, &body)
                .send()
                .await
                .unwrap(),
            409,
        )
        .await;
    }
    let mut mixed = valid.clone();
    mixed
        .board
        .parts
        .iter_mut()
        .find(|part| part.part_type == "queue.inbox")
        .unwrap()
        .part_type = "queue.work".into();
    status(
        f.submit(&owner, attempt, "v1-role", &mixed)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let mut mixed = serde_json::to_value(&valid).unwrap();
    mixed["lab"] = serde_json::to_value(
        f.pack().challenges["work-queue"].stages["s1"]
            .spec
            .lab
            .clone(),
    )
    .unwrap();
    mixed["lab"]["source"]["schema"] = json!(1);
    status(
        f.request("POST", "/v1/runs", Some(&owner))
            .header("Challenge-Attempt", attempt.to_string())
            .header("Idempotency-Key", "v1-source")
            .header("Content-Version", &f.pack().content_version)
            .json(&mixed)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    assert_eq!(f.count("runs").await, 0);
    assert_eq!(f.count("challenge_attempts").await, 0);
});

scenario!(
    protected_parts_cannot_be_moved_removed_unlocked_or_retyped,
    f,
    {
        let owner = f.actor().await;
        let valid = f.input("s1", board("ref"), 0);
        let protected = f.pack().challenges["work-queue"].stages["s1"]
            .spec
            .given
            .parts
            .clone();
        for anchor in protected {
            for edit in ["move", "remove", "unlock", "type", "property"] {
                let mut body = valid.clone();
                let index = body
                    .board
                    .parts
                    .iter()
                    .position(|part| part.id == anchor.id)
                    .unwrap();
                match edit {
                    "move" => body.board.parts[index].x += 1.0,
                    "remove" => {
                        body.board.parts.remove(index);
                    }
                    "unlock" => body.board.parts[index].locked = false,
                    "type" => body.board.parts[index].part_type = "queue.records".into(),
                    "property" => {
                        body.board.parts[index]
                            .props
                            .insert("untrusted".into(), PropertyValue::Bool(true));
                    }
                    _ => unreachable!(),
                }
                status(
                    f.submit(
                        &owner,
                        Uuid::now_v7(),
                        &format!("{}-{edit}", anchor.id),
                        &body,
                    )
                    .send()
                    .await
                    .unwrap(),
                    400,
                )
                .await;
            }
        }
        assert_eq!(f.count("runs").await, 0);
        assert_eq!(f.count("challenge_attempts").await, 0);
    }
);

scenario!(
    only_closed_integer_controls_inside_source_ranges_are_accepted,
    f,
    {
        let owner = f.actor().await;
        let valid = f.input("s1", board("ref"), 0);
        let cogore_content::LabSpec::WorkQueueV2 { source } = f.pack().challenges["work-queue"]
            .stages["s1"]
            .spec
            .lab
            .as_ref()
            .unwrap()
        else {
            panic!("V2 source required")
        };
        for (role, name, range) in [
            ("queue.inbox", "capacityJobs", source.policy.capacity_jobs),
            ("queue.inbox", "maxAttempts", source.policy.max_attempts),
            (
                "queue.dispatcher",
                "visibilityTimeoutMs",
                source.policy.visibility_timeout_ms,
            ),
            ("queue.timer", "retryDelayMs", source.policy.retry_delay_ms),
        ] {
            for (index, value) in [
                range.min as f64 - 1.0,
                range.max as f64 + 1.0,
                range.min as f64 + 0.5,
            ]
            .into_iter()
            .enumerate()
            {
                let mut body = valid.clone();
                setting(&mut body.board, role, name, value);
                status(
                    f.submit(&owner, Uuid::now_v7(), &format!("{name}-{index}"), &body)
                        .send()
                        .await
                        .unwrap(),
                    400,
                )
                .await;
            }
        }
        let mut selected = board("ref");
        setting(&mut selected, "queue.inbox", "capacityJobs", 3.0);
        setting(&mut selected, "queue.inbox", "maxAttempts", 2.0);
        setting(
            &mut selected,
            "queue.dispatcher",
            "visibilityTimeoutMs",
            61.0,
        );
        setting(&mut selected, "queue.timer", "retryDelayMs", 9.0);
        let body = f.input("s1", selected, 0);
        assert!(body.client_report.pass);
        let attempt = Uuid::now_v7();
        let result = status(
            f.submit(&owner, attempt, "allowed", &body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        f.assert_saved(&owner, attempt, &body, &result).await;
        assert_eq!(f.count("runs").await, 1);
    }
);

scenario!(graph_limits_routes_and_real_budget_are_enforced, f, {
    let owner = f.actor().await;
    let valid = f.input("s1", board("ref"), 0);
    let mut too_many = valid.clone();
    let store = too_many
        .board
        .parts
        .iter()
        .find(|part| part.part_type == "queue.records")
        .unwrap()
        .clone();
    for index in 0..25 {
        let mut extra = store.clone();
        extra.id = format!("extra{index}");
        too_many.board.parts.push(extra);
    }
    status(
        f.submit(&owner, Uuid::now_v7(), "part-limit", &too_many)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let mut too_many_links = valid.clone();
    for index in 0..65 {
        let mut link = valid.board.connections[0].clone();
        link.id = format!("extraLink{index}");
        link.cut = true;
        too_many_links.board.connections.push(link);
    }
    status(
        f.submit(&owner, Uuid::now_v7(), "link-limit", &too_many_links)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let mut invalid = valid.clone();
    invalid.board.connections[0].to.port = "unsupported".into();
    status(
        f.submit(&owner, Uuid::now_v7(), "route-port", &invalid)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let mut duplicate = valid.clone();
    let mut link = duplicate.board.connections[0].clone();
    link.id = "duplicateRoute".into();
    duplicate.board.connections.push(link);
    status(
        f.submit(&owner, Uuid::now_v7(), "duplicate-route", &duplicate)
            .send()
            .await
            .unwrap(),
        400,
    )
    .await;
    let mut expensive = board("ref");
    for index in 0..5 {
        let mut extra = store.clone();
        extra.id = format!("cost{index}");
        expensive.parts.push(extra);
    }
    let body = f.input("s1", expensive, 0);
    assert!(!body.client_report.pass);
    let native = serde_json::to_value(&body.client_report).unwrap();
    assert!(
        native["limits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|limit| limit["kind"] == "budget" && limit["pass"] == false)
    );
    let attempt = Uuid::now_v7();
    let result = status(
        f.submit(&owner, attempt, "budget", &body)
            .send()
            .await
            .unwrap(),
        201,
    )
    .await;
    f.assert_saved(&owner, attempt, &body, &result).await;
    assert_eq!(f.progress(&owner, attempt).await["nextStage"], 0);
    assert_eq!(f.count("runs").await, 1);
});

scenario!(
    concurrent_stage_retries_save_one_run_and_detect_conflict,
    f,
    {
        let owner = f.actor().await;
        let attempt = Uuid::now_v7();
        let body = f.input("s1", board("ref"), 0);
        let (first, second) = tokio::join!(
            f.submit(&owner, attempt, "same", &body).send(),
            f.submit(&owner, attempt, "same", &body).send()
        );
        let saved = status(first.unwrap(), 201).await;
        assert_eq!(status(second.unwrap(), 201).await, saved);
        assert_eq!(
            status(
                f.submit(&owner, attempt, "new-key", &body)
                    .send()
                    .await
                    .unwrap(),
                201
            )
            .await,
            saved
        );
        let mut changed = body.clone();
        changed.duration_ms += 1;
        for key in ["same", "changed"] {
            status(
                f.submit(&owner, attempt, key, &changed)
                    .send()
                    .await
                    .unwrap(),
                409,
            )
            .await;
        }
        assert_eq!(f.count("runs").await, 1);
        let second = f.input("s2", board("ref"), 0);
        let mut rival = second.clone();
        rival.duration_ms += 1;
        let (one, two) = tokio::join!(
            f.submit(&owner, attempt, "next-a", &second).send(),
            f.submit(&owner, attempt, "next-b", &rival).send()
        );
        let mut codes = [
            one.unwrap().status().as_u16(),
            two.unwrap().status().as_u16(),
        ];
        codes.sort();
        assert_eq!(codes, [201, 409]);
        assert_eq!(f.count("runs").await, 2);
        assert_eq!(f.progress(&owner, attempt).await["nextStage"], 2);
    }
);

scenario!(final_requires_exact_sixth_board_and_recomputed_report, f, {
    let owner = f.actor().await;
    let attempt = Uuid::now_v7();
    f.stages(&owner, attempt, &board("ref")).await;
    let altered = f.input("burn-in", board("alt"), 0);
    assert!(altered.client_report.pass);
    status(
        f.submit(&owner, attempt, "changed-board", &altered)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    let body = f.input("burn-in", board("ref"), 0);
    let mut forged = body.clone();
    forged.client_report.stars ^= 1;
    status(
        f.submit(&owner, attempt, "forged-final", &forged)
            .send()
            .await
            .unwrap(),
        409,
    )
    .await;
    assert!(f.progress(&owner, attempt).await["finalResult"].is_null());
    let (one, two) = tokio::join!(
        f.submit(&owner, attempt, "final-a", &body).send(),
        f.submit(&owner, attempt, "final-b", &body).send()
    );
    let saved = status(one.unwrap(), 201).await;
    assert_eq!(status(two.unwrap(), 201).await, saved);
    f.assert_saved(&owner, attempt, &body, &saved).await;
    assert_eq!(f.count("challenge_final_results").await, 1);
    assert_eq!(f.count("runs").await, 8);
});

scenario!(
    real_capacity_two_passes_stages_but_failed_final_is_permanent,
    f,
    {
        let owner = f.actor().await;
        let attempt = Uuid::now_v7();
        let mut selected = board("ref");
        setting(&mut selected, "queue.inbox", "capacityJobs", 2.0);
        f.stages(&owner, attempt, &selected).await;
        let body = f.input("burn-in", selected, 0);
        assert!(
            !body.client_report.pass,
            "The published final schedule must expose capacity 2"
        );
        let result = status(
            f.submit(&owner, attempt, "failed-final", &body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        f.assert_saved(&owner, attempt, &body, &result).await;
        assert_eq!(
            f.progress(&owner, attempt).await["finalResult"]["passed"],
            false
        );
        assert_eq!(
            status(
                f.submit(&owner, attempt, "retry-final", &body)
                    .send()
                    .await
                    .unwrap(),
                201
            )
            .await,
            result
        );
        let repaired = f.input("burn-in", board("ref"), 0);
        status(
            f.submit(&owner, attempt, "repair-after-final", &repaired)
                .send()
                .await
                .unwrap(),
            409,
        )
        .await;
        assert_eq!(f.count("challenge_final_results").await, 1);
        assert_eq!(f.count("runs").await, 7);
        let state: String = sqlx::query_scalar("SELECT state FROM challenge_attempts WHERE id=$1")
            .bind(attempt)
            .fetch_one(&f.pool)
            .await
            .unwrap();
        assert_eq!(state, "finished");
        let fresh = Uuid::now_v7();
        let first = f.input("s1", board("ref"), 0);
        status(
            f.submit(&owner, fresh, "new-attempt", &first)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        assert_eq!(f.progress(&owner, fresh).await["nextStage"], 1);
        assert_eq!(
            f.progress(&owner, attempt).await["finalResult"]["runId"],
            result["id"]
        );
    }
);

scenario!(
    private_replays_and_submissions_require_the_current_owner,
    f,
    {
        let owner = f.actor().await;
        let other = f.actor().await;
        let attempt = Uuid::now_v7();
        let body = f.input("s1", board("ref"), 0);
        let saved = status(
            f.submit(&owner, attempt, "saved", &body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        for path in [
            format!("/v1/runs/{}", saved["id"].as_str().unwrap()),
            format!("/v1/runs/{}/ghost", saved["id"].as_str().unwrap()),
            format!("/v1/me/challenges/work-queue?attemptId={attempt}"),
        ] {
            status(
                f.request("GET", &path, Some(&other)).send().await.unwrap(),
                404,
            )
            .await;
            status(f.request("GET", &path, None).send().await.unwrap(), 401).await;
        }
        status(
            f.request("POST", "/v1/runs", None)
                .header("Challenge-Attempt", Uuid::now_v7().to_string())
                .header("Content-Version", &f.pack().content_version)
                .header("Idempotency-Key", "guest")
                .json(&body)
                .send()
                .await
                .unwrap(),
            401,
        )
        .await;
        sqlx::query("DELETE FROM sessions WHERE user_id=$1")
            .bind(owner.user)
            .execute(&f.pool)
            .await
            .unwrap();
        status(
            f.submit(&owner, attempt, "saved", &body)
                .send()
                .await
                .unwrap(),
            401,
        )
        .await;
        assert_eq!(f.count("runs").await, 1);
        f.no_campaign_effects(owner.user).await;
    }
);

scenario!(
    changed_trusted_v2_source_is_history_and_cannot_extend_old_attempt,
    f,
    {
        let owner = f.actor().await;
        let attempt = Uuid::now_v7();
        let body = f.input("s1", board("ref"), 0);
        let saved = status(
            f.submit(&owner, attempt, "saved", &body)
                .send()
                .await
                .unwrap(),
            201,
        )
        .await;
        let mut changed = f.state.clone();
        let mut pack = f.pack().clone();
        pack.challenges
            .get_mut("work-queue")
            .unwrap()
            .spec
            .burn_in
            .seed += 1;
        changed.content = Some(Arc::new(pack));
        let (base, server) = serve(changed).await;
        let result = AssertUnwindSafe(async {
            let replay = status(
                f.client
                    .get(format!(
                        "{base}/v1/runs/{}/ghost",
                        saved["id"].as_str().unwrap()
                    ))
                    .header("Cookie", &owner.cookie)
                    .send()
                    .await
                    .unwrap(),
                200,
            )
            .await;
            assert_eq!(replay["current"], false);
            assert_eq!(replay["report"], saved["report"]);
            let progress = status(
                f.client
                    .get(format!(
                        "{base}/v1/me/challenges/work-queue?attemptId={attempt}"
                    ))
                    .header("Cookie", &owner.cookie)
                    .send()
                    .await
                    .unwrap(),
                200,
            )
            .await;
            assert_eq!(progress["current"], false);
            let second = f.input("s2", board("ref"), 0);
            status(
                f.client
                    .post(format!("{base}/v1/runs"))
                    .header("Origin", "http://localhost:4321")
                    .header("X-Cogore-CSRF", "1")
                    .header("Cookie", &owner.cookie)
                    .header("Challenge-Attempt", attempt.to_string())
                    .header("Content-Version", &f.pack().content_version)
                    .header("Idempotency-Key", "source-changed")
                    .json(&second)
                    .send()
                    .await
                    .unwrap(),
                409,
            )
            .await;
        })
        .catch_unwind()
        .await;
        server.abort();
        let _ = server.await;
        if let Err(error) = result {
            std::panic::resume_unwind(error);
        }
        assert_eq!(f.progress(&owner, attempt).await["nextStage"], 1);
        assert_eq!(f.count("runs").await, 1);
        let (simulator, input) = native_input(f.pack(), "s1", board("ref"), 0);
        assert!(matches!(
            simulator.checked_work_queue(&input).unwrap(),
            cogore_sim::labs::checked_queue::CheckedQueueSession::V2(_)
        ));
    }
);

scenario!(final_submit_progress_and_replay_keep_one_exact_result, f, {
    let owner = f.actor().await;
    let attempt = Uuid::now_v7();
    let selected = board("ref");
    let stages = f.stages(&owner, attempt, &selected).await;
    let body = f.input("burn-in", selected, 0);
    let mut guard = f.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(owner.user)
        .execute(&mut *guard)
        .await
        .unwrap();
    let request = f.submit(&owner, attempt, "overlap-final", &body);
    let submit = tokio::spawn(async move { request.send().await.unwrap() });
    let request = f.request("GET", "/v1/me/challenges/work-queue", Some(&owner));
    let latest = tokio::spawn(async move { request.send().await.unwrap() });
    let request = f.request(
        "GET",
        &format!("/v1/me/challenges/work-queue?attemptId={attempt}"),
        Some(&owner),
    );
    let explicit = tokio::spawn(async move { request.send().await.unwrap() });
    let request = f.request(
        "GET",
        &format!("/v1/runs/{}/ghost", stages[5]["id"].as_str().unwrap()),
        Some(&owner),
    );
    let replay = tokio::spawn(async move { request.send().await.unwrap() });
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let waiting: i64 = sqlx::query_scalar("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND state='active' AND wait_event_type='Lock' AND query='SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE'")
                .fetch_one(&f.pool).await.unwrap();
            if waiting == 4 {
                break;
            }
            tokio::task::yield_now().await;
        }
    }).await.expect("All four real requests must wait on the same owner");
    let started = std::time::Instant::now();
    guard.commit().await.unwrap();
    let saved = status(submit.await.unwrap(), 201).await;
    let latest = status(latest.await.unwrap(), 200).await;
    let explicit = status(explicit.await.unwrap(), 200).await;
    let replay = status(replay.await.unwrap(), 200).await;
    eprintln!(
        "V2 final/progress/stage-replay overlap: {} ms",
        started.elapsed().as_millis()
    );
    for progress in [latest, explicit] {
        assert_eq!(progress["attemptId"], attempt.to_string());
        assert_eq!(progress["current"], true);
        assert_eq!(progress["nextStage"], 6);
        assert_eq!(progress["stages"].as_array().unwrap().len(), 6);
        if !progress["finalResult"].is_null() {
            assert_eq!(progress["finalResult"]["runId"], saved["id"]);
        }
    }
    assert_eq!(replay["current"], true);
    assert_eq!(replay["runId"], stages[5]["id"]);
    assert_eq!(replay["report"], stages[5]["report"]);
    f.assert_saved(&owner, attempt, &body, &saved).await;
    let final_replay = format!("/v1/runs/{}/ghost", saved["id"].as_str().unwrap());
    for round in 0..4 {
        let started = std::time::Instant::now();
        let (submit, progress, replay) = tokio::join!(
            f.submit(&owner, attempt, "overlap-final", &body).send(),
            f.request("GET", "/v1/me/challenges/work-queue", Some(&owner))
                .send(),
            f.request("GET", &final_replay, Some(&owner)).send(),
        );
        let submit = status(submit.unwrap(), 201).await;
        let progress = status(progress.unwrap(), 200).await;
        let replay = status(replay.unwrap(), 200).await;
        eprintln!(
            "V2 saved-final/progress/final-replay overlap {round}: {} ms",
            started.elapsed().as_millis()
        );
        assert_eq!(submit, saved);
        assert_eq!(progress["finalResult"]["runId"], saved["id"]);
        assert_eq!(progress["current"], true);
        assert_eq!(replay["runId"], saved["id"]);
        assert_eq!(replay["current"], true);
        assert_eq!(replay["report"], saved["report"]);
    }
    assert_eq!(f.count("runs").await, 7);
    assert_eq!(f.count("challenge_stage_results").await, 6);
    assert_eq!(f.count("challenge_final_results").await, 1);
    f.no_campaign_effects(owner.user).await;
});
