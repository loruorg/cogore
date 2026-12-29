//! Personal data rules for the account export (GDPR Art. 15 and 20, CCPA right
//! to know). Every column of every table has one decision here. A test over
//! `information_schema` fails when a migration adds a column with no decision.
//! Keep `docs/privacy/data-inventory.md` true to this file.
use axum::http::HeaderMap;

/// The decision for the columns of one table.
pub struct Table {
    pub name: &'static str,
    /// Columns that the export copies when the row belongs to the person.
    pub export: &'static [&'static str],
    /// Sign-in secrets, keyed hashes and server keys. Never exported.
    pub secret: &'static [&'static str],
    /// Server state with no meaning for the person: object keys, scan
    /// positions, other people's ids, staff review data and shared content.
    pub internal: &'static [&'static str],
}

/// One part of the export JSON.
pub struct Section {
    pub name: &'static str,
    pub table: &'static str,
    /// A fixed SQL condition on the alias `t`. `$1` is the account id.
    pub filter: &'static str,
    pub order: &'static str,
    /// `None` exports every `export` column of the table.
    pub columns: Option<&'static [&'static str]>,
    /// A fixed JSON object expression that the row also gets.
    pub extra: Option<&'static str>,
}

const fn table(
    name: &'static str,
    export: &'static [&'static str],
    secret: &'static [&'static str],
    internal: &'static [&'static str],
) -> Table {
    Table {
        name,
        export,
        secret,
        internal,
    }
}

/// Every table in the `public` schema. Tables with no export columns hold no
/// row for one person, or hold only short-lived or internal state.
#[rustfmt::skip]
pub const TABLES: &[Table] = &[
    table(
        "users",
        &[
            "id", "handle", "display_name", "email", "email_verified_at", "locale", "country",
            "avatar_url", "role", "rev", "xp", "public_profile", "show_on_leaderboards", "prefs",
            "created_at", "deleted_at", "banned_until", "muted_until",
        ],
        &[],
        &[],
    ),
    table("age_confirmations", &["user_id", "confirmed_at"], &[], &[]),
    table(
        "identities",
        &[
            "id", "user_id", "provider", "provider_user_id", "provider_login", "email",
            "email_verified", "created_at",
        ],
        &[],
        &[],
    ),
    table(
        "sessions",
        &[
            "id", "user_id", "created_at", "last_seen_at", "expires_at", "idle_expires_at",
            "step_up_until", "mfa_ok", "device_label", "country", "ip_prefix", "user_agent_short",
            "step_up_method",
        ],
        &["token_hash"],
        &[],
    ),
    table(
        "passkeys",
        &["id", "user_id", "name", "created_at", "last_used_at"],
        &["credential_id", "passkey_json"],
        &[],
    ),
    table(
        "totp_secrets",
        &["user_id", "confirmed_at"],
        &["secret_enc"],
        &["last_used_step"],
    ),
    table(
        "recovery_codes",
        &["id", "user_id", "used_at"],
        &["code_hash", "lookup_mac", "lookup_key_id"],
        &[],
    ),
    table(
        "account_recovery",
        &[
            "id", "user_id", "started_at", "eligible_at", "expires_at", "completed_at",
            "cancelled_at",
        ],
        &["token_hash", "cancel_token_hash"],
        &[],
    ),
    table(
        "auth_flows",
        &[],
        &["token_hash", "state"],
        &["kind", "user_id", "expires_at", "consumed_at"],
    ),
    table(
        "email_codes",
        &[],
        &[
            "email_hash", "email_cipher", "code_hmac", "magic_token_hmac", "ip_hash",
        ],
        &[
            "id", "locale", "purpose", "user_id", "attempts", "created_at", "expires_at",
            "consumed_at",
        ],
    ),
    table(
        "pending_mfa",
        &[],
        &["token_hash", "ip_hash"],
        &["user_id", "expires_at", "consumed_at", "device_label", "country", "attempts"],
    ),
    table(
        "audit_log",
        &["id", "user_id", "kind", "meta", "created_at"],
        &["ip_hash"],
        &[],
    ),
    table(
        "account_exports",
        &["id", "user_id", "created_at", "expires_at"],
        &[],
        &["object_key"],
    ),
    table(
        "progress",
        &[
            "user_id", "level_ref", "best_report", "stars", "best_cost", "best_p99", "best_parts",
            "attempts", "first_pass_at", "updated_at", "verified",
        ],
        &[],
        &[],
    ),
    table(
        "verified_level_bests",
        &[
            "user_id", "level_ref", "cost", "p99", "parts", "stars", "best_run_id", "updated_at",
        ],
        &[],
        &[],
    ),
    table(
        "runs",
        &[
            "id", "user_id", "level_ref", "mode", "board_hash", "board", "seed", "sim_version",
            "report", "client_report", "score", "verified", "duration_ms", "edit_log", "answer",
            "checkpoints", "lab", "hint_tier", "created_at", "duel_id", "content_version",
            "challenge_attempt_id", "challenge_input_hash", "challenge_source_hash",
        ],
        &[],
        // The export puts the stored board in `board` and drops the object key.
        &["board_key"],
    ),
    table(
        "run_evaluations",
        &[
            "run_id", "sim_version", "content_version", "status", "report", "input_hash",
            "invalid_reason", "evaluated_at",
        ],
        &[],
        &[],
    ),
    table("run_path_inputs", &["run_id", "selection"], &[], &[]),
    table(
        "run_idempotency",
        &["user_id", "request_key", "response_status", "response_body", "created_at"],
        &[],
        &["body_hash"],
    ),
    table(
        "daily_results",
        &["n", "user_id", "run_id", "score", "created_at"],
        &[],
        &[],
    ),
    table(
        "daily_streaks",
        &[
            "user_id", "current_streak", "best_streak", "last_pass_date", "freezes",
            "last_gap_freezes",
        ],
        &[],
        &[],
    ),
    table(
        "season_standings",
        &["season", "user_id", "score", "days", "rank", "players", "final", "updated_at"],
        &[],
        &[],
    ),
    table("weekly_goals", &["user_id", "days", "updated_at"], &[], &[]),
    table("rivals", &["user_id", "rival_id", "created_at"], &[], &[]),
    table(
        "concept_memory",
        &[
            "user_id", "concept_id", "stability_days", "last_pass_at", "reviews", "lapses",
            "updated_at",
        ],
        &[],
        &[],
    ),
    table(
        "daily_mark_candidates",
        &["n", "user_id", "rank", "run_id", "score", "submitted_at"],
        &[],
        &[],
    ),
    table(
        "daily_mark_cohorts",
        &[],
        &[],
        &["n", "closed_at", "participant_count", "finalized_at", "rule_version"],
    ),
    table(
        "daily_levels",
        &[],
        &[],
        &["n", "date", "status", "level_spec", "texts", "gen_meta", "source"],
    ),
    table(
        "user_marks",
        &["user_id", "mark_id", "earned_at", "evidence"],
        &[],
        &[],
    ),
    table(
        "ratings",
        &["user_id", "rating", "rd", "vol", "games", "updated_at"],
        &[],
        &[],
    ),
    table(
        "duels",
        &[
            "id", "level_ref", "seed", "status", "started_at", "ends_at", "is_ghost", "mode",
            "created_at", "practice_seed", "content_version", "rating_status", "judged_at",
            "review_required", "chaos_started_at", "chaos_ends_at", "settled_at",
        ],
        &[],
        // `winner_id` can be the other player. Results are in duel_players.
        &["winner_id", "level_spec", "par", "core_key"],
    ),
    table(
        "duel_players",
        &[
            "duel_id", "user_id", "run_id", "score", "rating_before", "rating_after", "board_id",
            "initial_update", "is_ghost", "ghost_run_id", "rd_before", "vol_before", "submitted_at",
            "final_board", "practice_report", "report_hash", "invalid_reason", "update_bytes",
            "review_required", "chaos_edits", "slo_seconds",
        ],
        &[],
        &[],
    ),
    table(
        "duel_queue",
        &["user_id", "id", "mode", "rating", "queued_at", "last_seen_at", "duel_id"],
        &[],
        &["session_id"],
    ),
    table(
        "duel_tickets",
        &[],
        &["token_hash"],
        &["queue_id", "user_id", "session_id", "expires_at"],
    ),
    table(
        "duel_ghost_offers",
        &[],
        &[],
        &[
            "id", "queue_id", "source_duel", "source_user", "run_id", "rating", "expires_at",
        ],
    ),
    table(
        "duel_updates",
        &[
            "seq", "duel_id", "user_id", "board_id", "update_data", "received_at", "part_count",
            "physics_changed",
        ],
        &[],
        &["update_hash"],
    ),
    table(
        "duel_meters",
        &["seq", "duel_id", "user_id", "received_at", "through_seq", "report"],
        &[],
        &[],
    ),
    table(
        "duel_chaos_cards",
        &[
            "id", "duel_id", "user_id", "kind", "allowed_targets", "used_at", "target_id", "event",
        ],
        &[],
        // The target is the other player.
        &["target_user_id"],
    ),
    table(
        "duel_reward_activation",
        &[
            "user_id", "rule_version", "cursor_time", "cursor_id", "imported", "paid_ghosts",
            "unknown_time", "complete",
        ],
        &[],
        &[],
    ),
    table(
        "duel_reward_events",
        &[
            "duel_id", "user_id", "rule_version", "settled_at", "utc_date", "ghost_match", "result",
            "daily_ordinal", "paid_ghost_ordinal", "xp_delta", "counted_win", "reason",
        ],
        &[],
        // The opponent is another person.
        &["opponent_id"],
    ),
    table(
        "duel_reward_policy",
        &[],
        &[],
        &["singleton", "rule_version", "activated_at"],
    ),
    table(
        "boards",
        &[
            "id", "owner_id", "title", "level_ref", "kind", "size_bytes", "updated_at",
            "deleted_at",
        ],
        &[],
        // The export puts the document itself in `document`.
        &["r2_key", "sync_epoch"],
    ),
    table("board_ids", &[], &[], &["id"]),
    table(
        "rooms",
        &[
            "id", "owner_id", "board_id", "title", "max_members", "driver_id", "created_at",
            "closed_at",
        ],
        &["invite_code"],
        &[],
    ),
    table("room_members", &["room_id", "user_id", "role"], &[], &[]),
    table(
        "room_messages",
        &["id", "room_id", "user_id", "text", "status", "created_at"],
        &[],
        &[],
    ),
    table(
        "room_invites",
        &["room_id", "role", "created_by", "expires_at", "created_at"],
        &["token_hash"],
        &[],
    ),
    table(
        "room_runs",
        &[],
        &[],
        &[
            "room_id", "run_id", "level_ref", "input", "board_hash", "tick", "speed", "status",
            "started_at", "updated_at", "report", "revision", "max_tick",
        ],
    ),
    table(
        "shares",
        &[
            "id", "kind", "ref_id", "owner_id", "snapshot", "theme", "og_key", "created_at",
            "public", "report", "percentile", "locale", "title", "title_status", "content_version",
            "level_ref", "daily_number", "seed", "daily_closes_at",
        ],
        &[],
        &[],
    ),
    table(
        "friends",
        &["user_id", "friend_id", "created_at"],
        &[],
        &["notice_incarnation"],
    ),
    table(
        "friend_requests",
        &["id", "sender_id", "recipient_id", "created_at"],
        &[],
        &[],
    ),
    table(
        "friendship_incarnations",
        &[],
        &[],
        &[
            "id", "lower_user", "upper_user", "creation_revision", "created_transaction",
        ],
    ),
    table("leagues", &[], &[], &["id", "tier", "starts_at", "ends_at"]),
    table(
        "league_members",
        &["league_id", "user_id", "xp", "movement"],
        &[],
        &[],
    ),
    table(
        "user_levels",
        &[
            "id", "owner_id", "spec", "texts", "reference_board", "naive_board", "status", "issues",
            "par", "created_at",
        ],
        &["review_token_hash"],
        &[],
    ),
    table(
        "feedback",
        &["id", "user_id", "kind", "text", "context", "status", "created_at"],
        &[],
        // Staff triage output. The DSAR runbook gives it on request.
        &["triage"],
    ),
    table(
        "moderation_flags",
        &[
            "id", "reporter_id", "subject_kind", "subject_id", "reason", "status", "created_at",
            "resolved_at",
        ],
        &[],
        // Staff review data. The DSAR runbook gives it on request.
        &["scores", "details", "resolved_by"],
    ),
    table(
        "push_subscriptions",
        &["id", "user_id", "endpoint", "expires_at", "created_at"],
        &["keys"],
        &[],
    ),
    table(
        "retention_notice_state",
        &[
            "user_id", "daily_reminder_generation", "friend_record_generation",
            "friend_digest_generation", "last_verified_run_at", "last_verified_run_id",
            "idle_paused_at", "idle_anchor_at", "idle_epoch", "pause_notice_epoch",
            "peer_visibility_epoch",
        ],
        &[],
        &[],
    ),
    table(
        "retention_notices",
        &[
            "id", "user_id", "kind", "bucket", "consent_generation", "idle_epoch", "created_at",
            "read_at", "batch_purpose",
        ],
        &[],
        &[],
    ),
    table(
        "unsubscribe_tokens",
        &["user_id", "purpose", "issued_at", "expires_at", "used_at"],
        &["nonce_hash"],
        &["generation", "key_id"],
    ),
    table(
        "unsubscribe_keys",
        &[],
        &["fingerprint"],
        &["id", "verify_until", "last_token_expires_at"],
    ),
    table(
        "challenge_attempts",
        &[
            "user_id", "id", "challenge_id", "content_version", "sim_version", "source_hash",
            "burn_seed", "stage_count", "next_stage", "state", "created_at", "updated_at",
        ],
        &[],
        &[],
    ),
    table(
        "challenge_stage_results",
        &[
            "user_id", "attempt_id", "ordinal", "stage_id", "run_id", "input_hash",
            "submission_hash",
        ],
        &[],
        &[],
    ),
    table(
        "challenge_final_results",
        &[
            "user_id", "attempt_id", "run_id", "final_stage_run_id", "board_hash", "input_hash",
            "submission_hash", "completed_at",
        ],
        &[],
        &[],
    ),
    table(
        "leaderboard_snapshot_entries",
        &["scope", "rank", "user_id", "score", "run_id"],
        &[],
        &[],
    ),
    table(
        "leaderboard_snapshot_sets",
        &[],
        &[],
        &["scope", "captured_at", "source_version", "generation", "entry_count"],
    ),
    table("level_stats", &[], &[], &["level_ref", "metric", "bucket", "count"]),
    table("feature_flags", &[], &[], &["key", "value"]),
    table(
        "jobs",
        &[],
        &[],
        &[
            "id", "kind", "payload", "run_at", "attempts", "max_attempts", "locked_until", "status",
            "last_error", "dedupe_key", "lease_id",
        ],
    ),
    table(
        "llm_calls",
        &[],
        &[],
        &[
            "id", "purpose", "model", "input_tokens", "output_tokens", "cost_usd", "latency_ms",
            "ok", "created_at", "budget_date", "reservation_micro_usd", "completed_at",
            "budget_purpose", "daily_date", "reserved_slice_micro_usd", "reserved_free_micro_usd",
            "code_session_id",
        ],
    ),
    // Code practice: the filtered upload, the debrief and the feedback. Guest
    // sessions have no account and are not in any export.
    table(
        "code_sessions",
        &[
            "id", "user_id", "problem_id", "level", "language", "status", "created_at",
            "expires_at", "uploaded_at", "bundle", "debrief", "answers", "feedback", "error",
            "updated_at",
        ],
        &["upload_token_hash"],
        &["guest_hash"],
    ),
    table(
        "discord_links",
        &["user_id", "discord_id", "path", "role_path"],
        &[],
        &["role_due"],
    ),
    table(
        "discord_flows",
        &[],
        &["state_hash", "verifier"],
        &["user_id", "expires_at"],
    ),
    table(
        "discord_quizzes",
        &[],
        &[],
        &["id", "host", "questions", "position", "revealed", "expires_at"],
    ),
    table(
        "discord_quiz_answers",
        &["position", "choice"],
        &[],
        &["quiz_id", "member"],
    ),
    table(
        "discord_posts",
        &[],
        &[],
        &["kind", "day", "body", "attempts", "ready_at"],
    ),
    table("discord_known", &[], &[], &["item"]),
    table("telegram_updates", &[], &[], &["update_id", "received_at"]),
    table("telegram_links", &[], &["token_hash"], &["user_id", "expires_at"]),
    table(
        "telegram_chats",
        &["chat_id", "user_id", "hour_utc", "subject", "last_day", "touched_at"],
        &[],
        &["next_send"],
    ),
    table(
        "telegram_queue", &[], &[],
        &["id", "chat_id", "action", "subject", "day", "attempts", "ready_at", "expires_at"],
    ),
    table("telegram_rate", &[], &[], &["singleton", "next_send"]),
    table(
        "telegram_polls", &["question_id", "day", "expires_at"], &[],
        &["poll_id", "chat_id", "user_id"],
    ),
    // Study data that the person syncs. A row with no value is a deleted item.
    table(
        "study_items",
        &["user_id", "kind", "key", "value", "updated_at", "changed_at"],
        &[],
        &["value_bytes", "value_hash", "rev"],
    ),
    table(
        "study_state",
        &[],
        &[],
        &["user_id", "rev", "live", "bytes", "wiped_rev", "wiped_at"],
    ),
    table(
        "llm_daily_budget",
        &[],
        &[],
        &["date", "spent_micro_usd", "reserved_micro_usd"],
    ),
    table(
        "llm_purpose_budget",
        &[],
        &[],
        &[
            "date", "purpose", "spent_slice_micro_usd", "reserved_slice_micro_usd",
            "spent_free_micro_usd", "reserved_free_micro_usd",
        ],
    ),
    // Friend notice scan state. It holds ids and copies of run numbers that are
    // already in `runs`. It is deleted with the account and is not exported.
    table(
        "notice_acceptance_clock",
        &[],
        &[],
        &["singleton", "revision", "last_transaction"],
    ),
    table(
        "notice_current_checkpoints",
        &[],
        &[],
        &[
            "id", "user_id", "level_ref", "seed", "sim_version", "content_version",
            "authority_hash", "owner_generation", "boundary", "scan_token", "page_no", "after_run",
            "best", "state", "updated_at",
        ],
    ),
    table(
        "notice_evaluation_history",
        &[],
        &[],
        &[
            "run_id", "sim_version", "content_version", "revision", "user_id", "projection",
        ],
    ),
    table(
        "notice_evaluation_origins",
        &[],
        &[],
        &[
            "run_id", "sim_version", "content_version", "user_id", "baseline",
            "created_transaction", "final_transaction", "final_revision",
        ],
    ),
    table(
        "notice_evaluation_pending",
        &[],
        &[],
        &[
            "transaction_id", "run_id", "sim_version", "content_version", "user_id", "projection",
        ],
    ),
    table(
        "notice_friendship_pending",
        &[],
        &[],
        &["transaction_id", "incarnation"],
    ),
    table(
        "notice_owner_generations",
        &[],
        &[],
        &["user_id", "generation"],
    ),
    table(
        "notice_record_batches",
        &[],
        &[],
        &[
            "user_id", "purpose", "bucket", "generation", "first_created_at", "state",
        ],
    ),
    table(
        "notice_record_decisions",
        &[],
        &[],
        &[
            "source_run_id", "recipient_id", "purpose", "generation", "bucket", "before_revision",
            "result", "reason",
        ],
    ),
    table(
        "notice_record_refs",
        &[],
        &[],
        &[
            "user_id", "purpose", "bucket", "slot", "peer_id", "visibility_epoch", "incarnation",
            "level_ref", "sim_version", "content_version", "seed", "source_run_id",
            "source_revision", "source_at", "metrics", "source_cost", "source_p99",
            "source_parts", "old_cost", "old_p99", "old_parts", "target_cost", "target_p99",
            "target_parts", "old_cost_run", "old_p99_run", "old_parts_run", "target_cost_run",
            "target_p99_run", "target_parts_run",
        ],
    ),
    table(
        "notice_record_sources",
        &[],
        &[],
        &[
            "source_run_id", "user_id", "rule", "acceptance_revision", "before_revision",
            "visibility_epoch", "source_eligible", "level_ref", "seed", "sim_version",
            "content_version", "accepted_at", "new_cost", "new_p99", "new_parts", "phase",
            "source_cursor", "source_best", "improvement_mask", "friend_cursor", "recipient_id",
            "recipient_incarnation", "recipient_record_generation", "recipient_digest_generation",
            "recipient_bucket", "recipient_cursor", "recipient_best",
        ],
    ),
    table(
        "notice_run_history",
        &[],
        &[],
        &["run_id", "revision", "user_id", "projection"],
    ),
    table(
        "notice_run_origins",
        &[],
        &[],
        &[
            "run_id", "user_id", "baseline", "created_transaction", "final_transaction",
            "final_revision",
        ],
    ),
    table(
        "notice_run_pending",
        &[],
        &[],
        &["transaction_id", "run_id", "user_id", "projection"],
    ),
    table(
        "friend_digest_attempts",
        &[],
        &[],
        &[
            "user_id", "week_start", "generation", "prepared_at", "started_at", "completed_at",
            "state", "selection_sealed_at", "authority_hash",
        ],
    ),
    table(
        "friend_digest_selection",
        &[],
        &[],
        &[
            "user_id", "week_start", "slot", "bucket", "generation", "purpose", "source_slot",
            "peer_id", "visibility_epoch", "incarnation", "level_ref", "sim_version",
            "content_version", "seed", "source_run_id", "source_revision", "source_at", "metrics",
            "source_cost", "source_p99", "source_parts", "old_cost", "old_p99", "old_parts",
            "target_cost", "target_p99", "target_parts", "old_cost_run", "old_p99_run",
            "old_parts_run", "target_cost_run", "target_p99_run", "target_parts_run",
        ],
    ),
];

const fn section(
    name: &'static str,
    table: &'static str,
    filter: &'static str,
    order: &'static str,
) -> Section {
    Section {
        name,
        table,
        filter,
        order,
        columns: None,
        extra: None,
    }
}

const RUNS_OF_USER: &str = "t.run_id IN (SELECT id FROM runs WHERE user_id=$1)";

/// The export sections. Names stay stable for earlier export readers.
pub const SECTIONS: &[Section] = &[
    section("profile", "users", "t.id=$1", "t.id"),
    section(
        "ageConfirmation",
        "age_confirmations",
        "t.user_id=$1",
        "t.user_id",
    ),
    section(
        "identities",
        "identities",
        "t.user_id=$1",
        "t.created_at,t.id",
    ),
    section("sessions", "sessions", "t.user_id=$1", "t.created_at,t.id"),
    section("passkeys", "passkeys", "t.user_id=$1", "t.created_at,t.id"),
    section(
        "authenticatorApp",
        "totp_secrets",
        "t.user_id=$1",
        "t.user_id",
    ),
    section("recoveryCodes", "recovery_codes", "t.user_id=$1", "t.id"),
    section(
        "accountRecovery",
        "account_recovery",
        "t.user_id=$1",
        "t.started_at,t.id",
    ),
    section(
        "securityEvents",
        "audit_log",
        "t.user_id=$1",
        "t.created_at,t.id",
    ),
    section(
        "exports",
        "account_exports",
        "t.user_id=$1",
        "t.created_at,t.id",
    ),
    section("progress", "progress", "t.user_id=$1", "t.level_ref"),
    section(
        "verifiedBests",
        "verified_level_bests",
        "t.user_id=$1",
        "t.level_ref",
    ),
    section("runs", "runs", "t.user_id=$1", "t.created_at,t.id"),
    section(
        "runEvaluations",
        "run_evaluations",
        RUNS_OF_USER,
        "t.run_id,t.evaluated_at",
    ),
    section("runPathInputs", "run_path_inputs", RUNS_OF_USER, "t.run_id"),
    section(
        "runSubmissions",
        "run_idempotency",
        "t.user_id=$1",
        "t.created_at,t.request_key",
    ),
    section("dailyResults", "daily_results", "t.user_id=$1", "t.n"),
    section("dailyStreak", "daily_streaks", "t.user_id=$1", "t.user_id"),
    section(
        "conceptMemory",
        "concept_memory",
        "t.user_id=$1",
        "t.concept_id",
    ),
    section(
        "seasonStandings",
        "season_standings",
        "t.user_id=$1",
        "t.season",
    ),
    section("weeklyGoal", "weekly_goals", "t.user_id=$1", "t.user_id"),
    section(
        "rivals",
        "rivals",
        "t.user_id=$1",
        "t.created_at,t.rival_id",
    ),
    section(
        "dailyMarkCandidates",
        "daily_mark_candidates",
        "t.user_id=$1",
        "t.n",
    ),
    section(
        "marks",
        "user_marks",
        "t.user_id=$1",
        "t.earned_at,t.mark_id",
    ),
    section("ratings", "ratings", "t.user_id=$1", "t.user_id"),
    section(
        "duelMatches",
        "duels",
        "t.id IN (SELECT duel_id FROM duel_players WHERE user_id=$1)",
        "t.created_at,t.id",
    ),
    section("duels", "duel_players", "t.user_id=$1", "t.duel_id"),
    section("duelQueue", "duel_queue", "t.user_id=$1", "t.queued_at"),
    section("duelUpdates", "duel_updates", "t.user_id=$1", "t.seq"),
    section("duelMeters", "duel_meters", "t.user_id=$1", "t.seq"),
    section(
        "duelChaosCards",
        "duel_chaos_cards",
        "t.user_id=$1",
        "t.duel_id,t.id",
    ),
    section(
        "duelRewardImport",
        "duel_reward_activation",
        "t.user_id=$1",
        "t.user_id",
    ),
    section(
        "duelRewards",
        "duel_reward_events",
        "t.user_id=$1",
        "t.settled_at,t.duel_id",
    ),
    section("boards", "boards", "t.owner_id=$1", "t.updated_at,t.id"),
    section(
        "rooms",
        "rooms",
        "t.owner_id=$1 OR EXISTS(SELECT 1 FROM room_members m WHERE m.room_id=t.id AND m.user_id=$1)",
        "t.created_at,t.id",
    ),
    section(
        "roomMemberships",
        "room_members",
        "t.user_id=$1",
        "t.room_id",
    ),
    section(
        "messages",
        "room_messages",
        "t.user_id=$1",
        "t.created_at,t.id",
    ),
    section(
        "roomInvites",
        "room_invites",
        "t.created_by=$1",
        "t.created_at",
    ),
    section("shares", "shares", "t.owner_id=$1", "t.created_at,t.id"),
    section(
        "friends",
        "friends",
        "t.user_id=$1",
        "t.created_at,t.friend_id",
    ),
    section(
        "friendRequests",
        "friend_requests",
        "t.sender_id=$1 OR t.recipient_id=$1",
        "t.created_at,t.id",
    ),
    section("leagues", "league_members", "t.user_id=$1", "t.league_id"),
    section(
        "levels",
        "user_levels",
        "t.owner_id=$1",
        "t.created_at,t.id",
    ),
    section("feedback", "feedback", "t.user_id=$1", "t.created_at,t.id"),
    Section {
        name: "reports",
        table: "moderation_flags",
        filter: "t.reporter_id=$1",
        order: "t.created_at,t.id",
        columns: Some(&[
            "id",
            "subject_kind",
            "subject_id",
            "reason",
            "status",
            "created_at",
            "resolved_at",
        ]),
        extra: None,
    },
    Section {
        name: "profileTextRequests",
        table: "moderation_flags",
        filter: "t.subject_kind='profile_text' AND t.subject_id=($1::uuid)::text",
        order: "t.created_at,t.id",
        columns: Some(&["id", "status", "created_at"]),
        extra: Some("jsonb_build_object('proposed',t.details->'proposed')"),
    },
    section(
        "pushSubscriptions",
        "push_subscriptions",
        "t.user_id=$1",
        "t.created_at,t.id",
    ),
    section(
        "noticeState",
        "retention_notice_state",
        "t.user_id=$1",
        "t.user_id",
    ),
    section(
        "notices",
        "retention_notices",
        "t.user_id=$1",
        "t.created_at,t.id",
    ),
    section(
        "unsubscribeLinks",
        "unsubscribe_tokens",
        "t.user_id=$1",
        "t.issued_at",
    ),
    section(
        "challengeAttempts",
        "challenge_attempts",
        "t.user_id=$1",
        "t.created_at,t.id",
    ),
    section(
        "challengeStages",
        "challenge_stage_results",
        "t.user_id=$1",
        "t.attempt_id,t.ordinal",
    ),
    section(
        "challengeResults",
        "challenge_final_results",
        "t.user_id=$1",
        "t.completed_at",
    ),
    section(
        "leaderboardEntries",
        "leaderboard_snapshot_entries",
        "t.user_id=$1",
        "t.scope,t.rank",
    ),
    section(
        "codePractice",
        "code_sessions",
        "t.user_id=$1",
        "t.created_at,t.id",
    ),
    section("discord", "discord_links", "t.user_id=$1", "t.user_id"),
    section(
        "discordQuizzes",
        "discord_quiz_answers",
        "t.member=(SELECT discord_id FROM discord_links WHERE user_id=$1)",
        "t.quiz_id,t.position",
    ),
    section("telegram", "telegram_chats", "t.user_id=$1", "t.chat_id"),
    section(
        "telegramQuizzes",
        "telegram_polls",
        "t.user_id=$1",
        "t.day,t.question_id",
    ),
    section("study", "study_items", "t.user_id=$1", "t.kind,t.key"),
];

pub fn table_rules(name: &str) -> Option<&'static Table> {
    TABLES.iter().find(|table| table.name == name)
}

/// The fixed SELECT for one section. All names are constants from this file.
pub fn section_query(section: &Section) -> String {
    let rules = table_rules(section.table).expect("export section table is classified");
    let columns = section.columns.unwrap_or(rules.export);
    let pairs = columns
        .iter()
        .map(|column| format!("'{column}',t.{column}"))
        .collect::<Vec<_>>()
        .join(",");
    let row = match section.extra {
        Some(extra) => format!("jsonb_build_object({pairs})||{extra}"),
        None => format!("jsonb_build_object({pairs})"),
    };
    format!(
        "SELECT {row} FROM {} t WHERE {} ORDER BY {}",
        section.table, section.filter, section.order
    )
}

/// `Sec-GPC: 1` is the Global Privacy Control signal. Cogore does not sell or
/// share personal data, so the signal changes no processing. It is never stored.
pub fn gpc(headers: &HeaderMap) -> bool {
    headers
        .get("sec-gpc")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.trim() == "1")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_table_and_column_has_one_decision() {
        let mut names = BTreeSet::new();
        for table in TABLES {
            assert!(names.insert(table.name), "repeated table {}", table.name);
            let mut columns = BTreeSet::new();
            for column in table
                .export
                .iter()
                .chain(table.secret)
                .chain(table.internal)
            {
                assert!(
                    columns.insert(*column),
                    "{}.{column} has two decisions",
                    table.name
                );
                assert!(
                    column.bytes().all(|byte| byte.is_ascii_lowercase()
                        || byte.is_ascii_digit()
                        || byte == b'_'),
                    "{}.{column} is not a plain column name",
                    table.name
                );
            }
        }
    }

    #[test]
    fn sections_use_only_exported_columns_and_known_tables() {
        let mut names = BTreeSet::new();
        for section in SECTIONS {
            assert!(
                names.insert(section.name),
                "repeated section {}",
                section.name
            );
            let rules = table_rules(section.table).expect("section table is classified");
            assert!(
                !rules.export.is_empty(),
                "{} exports nothing",
                section.table
            );
            for column in section.columns.unwrap_or(rules.export) {
                assert!(
                    rules.export.contains(column),
                    "{}.{column} is not an export column",
                    section.table
                );
            }
            assert!(
                section.filter.contains("$1"),
                "{} has no owner filter",
                section.name
            );
            assert!(section_query(section).starts_with("SELECT jsonb_build_object("));
        }
        // Every table with export columns has at least one section.
        for table in TABLES.iter().filter(|table| !table.export.is_empty()) {
            assert!(
                SECTIONS.iter().any(|section| section.table == table.name),
                "{} has export columns but no section",
                table.name
            );
        }
    }

    #[test]
    fn secrets_are_never_exported() {
        for section in SECTIONS {
            let query = section_query(section);
            for secret in table_rules(section.table).unwrap().secret {
                assert!(
                    !query.contains(&format!("t.{secret}")),
                    "{secret} is selected"
                );
            }
        }
        for name in [
            "sessions",
            "passkeys",
            "totp_secrets",
            "recovery_codes",
            "user_levels",
        ] {
            assert!(!table_rules(name).unwrap().secret.is_empty());
        }
    }

    #[test]
    fn gpc_reads_only_the_exact_signal() {
        let mut headers = HeaderMap::new();
        assert!(!gpc(&headers));
        headers.insert("sec-gpc", "1".parse().unwrap());
        assert!(gpc(&headers));
        headers.insert("sec-gpc", "0".parse().unwrap());
        assert!(!gpc(&headers));
    }
}
