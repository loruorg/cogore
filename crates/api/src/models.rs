mod unique_board;
use std::collections::BTreeMap;

pub use crate::handlers::challenges::{
    ChallengeProgress, ChallengeReplay, FinalResult, StageResult,
};
use cogore_content::{BoardCheckpoint, BoardSnapshot, LevelSpec, LevelText, PlayerAnswer};
use cogore_sim::report::TestReport;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

// The schema builder fills these markers from the authoritative Rust schemas.
#[derive(ToSchema)]
#[schema(as = BoardSnapshot)]
pub struct BoardSchema {}
#[derive(ToSchema)]
#[schema(as = TestReport)]
pub struct ReportSchema {}
#[derive(ToSchema)]
#[schema(as = LevelSpec)]
pub struct LevelSchema {}
#[derive(ToSchema)]
#[schema(as = LevelText)]
pub struct LevelTextSchema {}
#[derive(ToSchema)]
#[schema(as = PlayerAnswer)]
pub struct PlayerAnswerSchema {}
#[derive(ToSchema)]
#[schema(as = BoardCheckpoint)]
pub struct BoardCheckpointSchema {}
#[derive(ToSchema)]
#[schema(as = LabSpec)]
pub struct LabSchema {}
#[derive(ToSchema)]
#[schema(as = PathSelection)]
pub struct PathSelectionSchema {}

#[derive(ToSchema)]
#[schema(as = Event)]
pub struct EventSchema {}

#[derive(ToSchema)]
#[schema(as = RoomCommand)]
pub struct RoomCommandSchema {}
#[derive(ToSchema)]
#[schema(as = RoomState)]
pub struct RoomStateSchema {}

macro_rules! model {
    ($name:ident { $($(#[$attr:meta])* $field:ident : $kind:ty),* $(,)? }) => {
        #[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
        #[serde(rename_all = "camelCase")]
        pub struct $name { $($(#[$attr])* pub $field: $kind),* }
    };
}

model!(Health { status: String });
model!(Accepted { accepted: bool });
model!(EmailStart {
    email: String,
    locale: String,
    turnstile: String
});
model!(EmailLink {
    t: String,
    /// The sign-up answer "I am 16 or older". Only a new account needs it.
    #[serde(default, skip_serializing_if = "Option::is_none")] #[schema(required = false)] age_confirmed: Option<bool>
});
model!(EmailLinkPreview {
    masked_email: String,
    expires_at: String
});
model!(AuthMethods {
    /// GitHub sign-in is on. The API has both GitHub OAuth values.
    github: bool
});
model!(GithubConfirm {
    /// The `flow` value from the page address after GitHub.
    flow: String,
    /// The six-digit code from the account email.
    code: String
});
model!(EmailVerify {
    email: String,
    code: String,
    /// The sign-up answer "I am 16 or older". Only a new account needs it.
    #[serde(default, skip_serializing_if = "Option::is_none")] #[schema(required = false)] age_confirmed: Option<bool>
});
model!(AuthResult { needs2fa: bool, pending_token: Option<String>, user: Option<User>, #[serde(skip_serializing_if="Option::is_none")] recovery_codes: Option<Vec<String>> });
model!(MfaVerify {
    pending_token: String,
    method: MfaMethod,
    code: String
});
model!(User {
    id: String, handle: String, display_name: String, locale: String,
    country: Option<String>, avatar_url: Option<String>, role: UserRole,
    rev: String, xp: u64, public_profile: bool, show_on_leaderboards: bool,
    prefs: Preferences, email: Option<String>, email_verified: bool, mfa_enabled: bool,
    has_passkeys: bool, created_at: String, deletion_scheduled_at: Option<String>, recovery: Option<AccountRecovery>
});
model!(ProfilePatch {
    handle: Option<String>, display_name: Option<String>, locale: Option<String>,
    country: Option<String>, public_profile: Option<bool>, show_on_leaderboards: Option<bool>,
    prefs: Option<PreferencesPatch>
});
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreferencesPatch {
    pub theme: Option<String>,
    pub reduced_motion: Option<bool>,
    pub sound: Option<bool>,
    pub daily_reminder: Option<bool>,
    pub vibration: Option<bool>,
    pub timezone: Option<String>,
    pub web_push: Option<bool>,
    pub follow_os_theme: Option<bool>,
    pub board_label_size_px: Option<u16>,
    pub routing: Option<RoutingStyle>,
    pub key_bindings: Option<BTreeMap<String, KeyBinding>>,
    pub duel_matchmaking: Option<bool>,
    pub friend_record_notices: Option<bool>,
    pub friend_record_digest: Option<bool>,
}
fn default_true() -> bool {
    true
}
#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(transparent)]
#[schema(value_type=String, pattern="^(0|[1-9][0-9]{0,17}|[1-8][0-9]{18}|9[0-1][0-9]{17}|92[0-1][0-9]{16}|922[0-2][0-9]{15}|9223[0-2][0-9]{14}|92233[0-6][0-9]{13}|922337[0-1][0-9]{12}|92233720[0-2][0-9]{10}|922337203[0-5][0-9]{9}|9223372036[0-7][0-9]{8}|92233720368[0-4][0-9]{7}|922337203685[0-3][0-9]{6}|9223372036854[0-6][0-9]{5}|92233720368547[0-6][0-9]{4}|922337203685477[0-4][0-9]{3}|9223372036854775[0-7][0-9]{2}|922337203685477580[0-6]|9223372036854775807)$(?![\\s\\S])")]
pub struct NoticeGeneration(pub String);
impl<'de> Deserialize<'de> for NoticeGeneration {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        if value.is_empty()
            || value.len() > 19
            || !value.bytes().all(|b| b.is_ascii_digit())
            || value.len() > 1 && value.starts_with('0')
            || value.parse::<i64>().is_err()
        {
            return Err(serde::de::Error::custom(
                "Notice generation must be a canonical nonnegative i64 string",
            ));
        }
        Ok(Self(value))
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum NoticePurpose {
    DailyReminder,
    FriendRecordNotices,
    FriendDigest,
}
model!(NoticeState {
    purpose: NoticePurpose,
    enabled: bool,
    generation: NoticeGeneration,
    idle_paused: bool
});
model!(NoticeSettings { items: Vec<NoticeState> });
#[derive(Clone, Copy, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum NoticeKind {
    ReminderPaused,
    FriendRecordBeaten,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum NoticeMetric {
    Cost,
    P99,
    Parts,
}
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NoticePeer {
    pub user_id: String,
    pub handle: String,
    pub display_name: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NoticeRecord {
    pub peer: NoticePeer,
    pub level_id: String,
    #[schema(min_items = 1, max_items = 3)]
    pub metrics: Vec<NoticeMetric>,
}
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Notice {
    pub id: String,
    pub kind: NoticeKind,
    pub created_at: String,
    pub read_at: Option<String>,
    #[schema(max_items = 3)]
    pub records: Vec<NoticeRecord>,
}
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NoticePage {
    #[schema(max_items = 20)]
    pub items: Vec<Notice>,
    pub next_cursor: Option<String>,
    pub pending: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnableNotice {
    pub expected_generation: NoticeGeneration,
}

model!(AccountRecovery {
    eligible_at: String,
    expires_at: String
});
model!(Preferences {
    theme: String, reduced_motion: bool, sound: bool, daily_reminder: bool,
    #[serde(default = "default_true")] vibration: bool,
    timezone: Option<String>, web_push: bool, follow_os_theme: bool,
    board_label_size_px: u16, routing: RoutingStyle, key_bindings: BTreeMap<String, KeyBinding>,
    duel_matchmaking: bool
});
model!(Session {
    id: String, device_label: String, country: Option<String>,
    created_at: String, last_seen_at: String, current: bool
});
model!(SessionList { items: Vec<Session> });
model!(StepUp { method: StepUpMethod, code: Option<String>, challenge_id: Option<String>, credential: Option<Value> });
model!(StepUpResult { expires_at: String });
model!(TotpSetup {
    secret: String,
    otpauth_uri: String,
    qr_svg: String
});
model!(Code { code: String });
model!(RecoveryCodes { codes: Vec<String> });
model!(PasskeyRegistration { passkey: Passkey, recovery_codes: Option<Vec<String>> });
model!(PasskeyStart { name: Option<String> });
model!(PasskeyChallenge {
    challenge_id: String,
    public_key: Value
});
model!(PasskeyFinish {
    challenge_id: String,
    credential: Value
});
model!(Passkey { id: String, name: String, created_at: String, last_used_at: Option<String> });
model!(PasskeyList { items: Vec<Passkey> });
model!(Identity { provider: String, provider_login: Option<String>, email: Option<String>, email_verified: bool });
model!(IdentityList { items: Vec<Identity> });
model!(EmailChange { email: String });
model!(Export {
    url: String,
    expires_at: String
});
model!(Deletion { delete_at: String });
model!(SecurityEvent { id: String, kind: String, meta: BTreeMap<String, Value>, created_at: String });
model!(SecurityEvents { items: Vec<SecurityEvent>, next_cursor: Option<String> });
model!(Progress { entries: Vec<ProgressEntry> });
model!(ProgressClaim { guest_id: String, entries: Vec<ProgressEntry> });

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEntry {
    pub level_ref: String,
    #[schema(value_type = ReportSchema)]
    pub best_report: TestReport,
    pub stars: u8,
    pub best_cost: f64,
    pub best_p99: f64,
    pub best_parts: u32,
    pub attempts: u32,
    pub first_pass_at: Option<String>,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunRequest {
    pub level_ref: String,
    #[schema(value_type = BoardSchema)]
    #[serde(deserialize_with = "unique_board::deserialize")]
    pub board: BoardSnapshot,
    /// Decimal u64 string. The server chooses the fixed seed for ranked play.
    #[serde(with = "cogore_content::seed")]
    #[schema(value_type = String, pattern = "^(0|[1-9][0-9]{0,19})$")]
    pub seed: u64,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "path_selection"
    )]
    #[schema(value_type = PathSelectionSchema, required = false)]
    pub path_selection: Option<cogore_content::path::PathSelection>,
    pub mode: RunMode,
    #[schema(value_type = ReportSchema)]
    pub client_report: TestReport,
    pub duration_ms: u64,
    pub edit_log: Option<Vec<EditEvent>>,
    #[serde(default)]
    #[schema(minimum = 0, maximum = 3)]
    pub hint_tier: u8,
    #[schema(value_type = Option<PlayerAnswerSchema>)]
    pub answer: Option<PlayerAnswer>,
    pub edits: Option<u32>,
    #[serde(default)]
    #[schema(value_type = Vec<BoardCheckpointSchema>)]
    pub checkpoints: Vec<BoardCheckpoint>,
    #[schema(value_type = Option<LabSchema>)]
    pub lab: Option<cogore_content::LabSpec>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RunResponse {
    pub id: String,
    #[schema(value_type = ReportSchema)]
    pub report: TestReport,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = PathSelectionSchema, required = false)]
    pub path_selection: Option<cogore_content::path::PathSelection>,
    pub verified: bool,
    pub stars: u8,
    pub rank: Option<u32>,
    pub percentiles: Percentiles,
    pub board_hash: String,
    /// RET-15: why a Daily request was saved as practice. Absent for other runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub practice_reason: Option<PracticeReason>,
}

model!(EditEvent { at_ms: u64, kind: String, part_id: Option<String> });
model!(Percentiles { cost: Option<f64>, p99: Option<f64>, parts: Option<f64>, estimated: bool });
model!(HistogramBucket {
    lower: f64,
    upper: f64,
    count: u64
});
model!(Histograms { level_ref: String, cost: Vec<HistogramBucket>, p99: Vec<HistogramBucket>, parts: Vec<HistogramBucket>, updated_at: String });
model!(TopDesigns { items: Vec<TopDesign>, next_cursor: Option<String> });
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TopDesign {
    pub run_id: String,
    #[schema(value_type = BoardSchema)]
    pub board: BoardSnapshot,
    #[schema(value_type = ReportSchema)]
    pub report: TestReport,
    pub identical_players: u32,
}
model!(Daily { n: u32, date: String, level_ref: String, pack_urls: BTreeMap<String, String>, opens_at: String, closes_at: String, server_time: String });
model!(DailyArchive { items: Vec<Daily>, next_cursor: Option<String> });
model!(DailyPlayerResult { daily_number: u32, ranked: Option<RunSummary>, best_practice: Option<RunSummary> });
model!(Leaderboard {
    scope: String, period: String, items: Vec<LeaderboardEntry>, next_cursor: Option<String>, me: Option<LeaderboardEntry>,
    /// RET-09: the number of ranked entries after all filters.
    total: u64
});
model!(LeaderboardEntry {
    /// RET-08: equal scores share a rank.
    rank: u32, user_id: String, handle: String, country: Option<String>, score: f64, submitted_at: String, identical_designs: Option<u32>, highlight_eligible: bool,
    /// RET-09: run numbers of the ranked result. Null for duel and league scopes.
    cost_usd_month: Option<f64>, p99_ms: Option<f64>, parts: Option<u32>,
    /// RET-09: build time of the ranked run in milliseconds.
    solve_ms: Option<u64>
});
model!(HintRequest { level_ref: String, parts: Vec<PartCount>, postmortem: Vec<HintCause>, tiers_seen: Vec<u8>, turnstile: Option<String> });
model!(PartCount {
    part_type: String,
    count: u32
});
model!(HintCause { metric: String, part_type: Option<String>, value: f64, threshold: f64 });
model!(Hint {
    hint: String,
    /// Always null. Use focusPartType.
    focus_part_id: Option<String>,
    concept: Option<String>, source: HintSource,
    /// JEV-12: a part type that is on the board. "Show me" moves the camera to its first part.
    focus_part_type: Option<String>
});
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum ShareCreate {
    Run {
        source: RunShareSource,
        #[serde(flatten)]
        options: ShareOptions,
        turnstile: Option<String>,
    },
    Daily {
        #[serde(rename = "dailyNumber")]
        daily_number: u32,
        source: RunShareSource,
        #[serde(flatten)]
        options: ShareOptions,
        turnstile: Option<String>,
    },
    Board {
        source: BoardShareSource,
        #[serde(flatten)]
        options: ShareOptions,
        turnstile: Option<String>,
    },
    Profile {
        #[serde(rename = "userId")]
        user_id: String,
        #[serde(flatten)]
        options: ShareOptions,
    },
}
model!(ShareOptions {
    theme: Option<String>, #[schema(value_type=Option<String>)] locale: Option<cogore_content::Locale>,
    #[serde(default)] public: bool, title: Option<String>
});
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum RunShareSource {
    Saved {
        #[serde(rename = "runId")]
        run_id: String,
    },
    Snapshot {
        #[serde(rename = "levelRef")]
        level_ref: String,
        #[schema(value_type=BoardSchema)]
        board: Box<BoardSnapshot>,
        #[serde(with = "cogore_content::seed")]
        #[schema(value_type=String)]
        seed: u64,
        #[schema(value_type=Option<PlayerAnswerSchema>)]
        answer: Option<PlayerAnswer>,
        #[serde(rename = "hintTier", default)]
        #[schema(maximum = 3)]
        hint_tier: u8,
        #[serde(default)]
        #[schema(value_type=Vec<BoardCheckpointSchema>)]
        checkpoints: Vec<BoardCheckpoint>,
        #[schema(value_type=Option<LabSchema>)]
        lab: Option<Box<cogore_content::LabSpec>>,
        #[serde(
            rename = "pathSelection",
            default,
            skip_serializing_if = "Option::is_none"
        )]
        #[schema(value_type = PathSelectionSchema, required = false)]
        path_selection: Option<cogore_content::path::PathSelection>,
    },
}

/// A guest snapshot is an immutable share. It does not create a cloud document.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum BoardShareSource {
    Saved {
        #[serde(rename = "boardId")]
        board_id: String,
    },
    Snapshot {
        title: String,
        #[serde(rename = "levelRef")]
        level_ref: Option<String>,
        #[schema(value_type = BoardSchema)]
        snapshot: BoardSnapshot,
    },
}
model!(Share { id: String, kind: ShareKind, ref_id: String, url: String, og_url: Option<String>, created_at: String, public: bool, #[schema(value_type=String)] locale: cogore_content::Locale, title: String, title_status: ShareTitleStatus, content_version: Option<String>, result: Option<ShareResult>, payload: SharePayload });
model!(ShareResult { pass: bool, stars: u8, cost_usd_month: f64, p99_ms: f64, parts: u32, percentiles: Percentiles, rank: Option<u32> });
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShareTitleStatus {
    Pending,
    Approved,
    Held,
    Blocked,
}
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DesignAccess {
    Available,
    PassRequired,
    DailyOpen,
}
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum SharePayload {
    Run {
        #[serde(flatten)]
        design: SharedRunDesign,
    },
    Daily {
        #[serde(rename = "dailyNumber")]
        daily_number: u32,
        #[serde(rename = "closesAt")]
        closes_at: String,
        #[serde(flatten)]
        design: SharedRunDesign,
    },
    Board {
        title: String,
        #[serde(rename = "levelRef")]
        level_ref: Option<String>,
        #[schema(value_type=BoardSchema)]
        snapshot: BoardSnapshot,
    },
    Profile {
        #[serde(rename = "userId")]
        user_id: String,
        handle: String,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SharedRunDesign {
    pub run_id: Option<String>,
    pub level_ref: String,
    #[schema(value_type=BoardSchema)]
    pub preview_board: BoardSnapshot,
    #[schema(value_type=Option<BoardSchema>)]
    pub snapshot: Option<BoardSnapshot>,
    #[schema(value_type=Option<ReportSchema>)]
    pub report: Option<TestReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = PlayerAnswerSchema, required = false)]
    pub answer: Option<PlayerAnswer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(maximum = 3)]
    pub hint_tier: Option<u8>,
    pub design_access: DesignAccess,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = PathSelectionSchema, required = false)]
    pub path_selection: Option<cogore_content::path::PathSelection>,
}
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct Oembed {
    #[serde(rename = "type")]
    pub kind: OembedKind,
    pub version: String,
    pub title: String,
    pub author_name: String,
    pub provider_name: String,
    pub provider_url: String,
    pub html: String,
    pub width: u32,
    pub height: u32,
}
model!(FeedbackCreate { kind: FeedbackKind, text: String, context: BTreeMap<String, Value> });
model!(Created { id: String });
model!(ClientError { name: String, message: String, route: String, build_id: String, stack: Option<String> });

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BoardCreate {
    /// Full Yjs v2 update, encoded with URL-safe base64 without padding.
    /// When present, this document replaces the simulation snapshot for cloud storage.
    #[serde(default)]
    pub sync_update_v2: Option<String>,
    pub title: String,
    pub level_ref: Option<String>,
    pub kind: BoardKind,
    #[schema(value_type = BoardSchema)]
    pub snapshot: BoardSnapshot,
}
model!(Board { id: String, owner_id: String, title: String, level_ref: Option<String>, kind: BoardKind, size_bytes: u64, updated_at: String });
model!(Boards { items: Vec<Board>, next_cursor: Option<String> });
model!(SyncToken {
    token: String,
    doc_id: String,
    role: DocRole,
    expires_at: String,
    url: String
});
model!(RoomCreate { title: String, level_ref: Option<String>, max_members: u8 });
model!(Room { id: String, owner_id: String, board_id: String, title: String, max_members: u8, members: Vec<RoomMember>, driver_id: Option<String>, created_at: String, closed_at: Option<String> });
model!(RoomMember {
    user_id: String,
    handle: String,
    role: RoomRole
});
model!(RoomInviteRequest { role: DocRole });
model!(RoomInvite {
    code: String,
    url: String,
    expires_at: String,
    role: DocRole
});
model!(ChatCreate { text: String });
model!(ChatMessage {
    id: String,
    room_id: String,
    user_id: String,
    text: String,
    status: ChatStatus,
    created_at: String
});
model!(ChatHistory { items: Vec<ChatMessage>, next_cursor: Option<String> });
model!(DuelQueueRequest { mode: DuelMode });
model!(DuelTicket {
    ticket: String,
    expires_at: String,
    url: String
});
model!(Duel {
    id: String, level_ref: String, mode: DuelMode, phase: DuelPhase, rating_status: DuelRatingStatus, my_board_id: Option<String>, status: DuelStatus, started_at: Option<String>, ends_at: Option<String>, winner_id: Option<String>, is_ghost: bool, players: Vec<DuelPlayer>,
    /// COL-01: the decimal seed that duel run submissions must use. The burn-in seed stays hidden.
    practice_seed: String
});
model!(DuelPlayer { user_id: String, handle: String, score: Option<u32>, rating_before: f64, rating_after: Option<f64> });
model!(DuelHistory { items: Vec<Duel>, next_cursor: Option<String> });
model!(DuelMeters { player_id: String, part_count: u32, slo_passes: BTreeMap<String, bool> });
model!(DuelState { server_time: String, duel: Option<Duel>, queued_at: Option<String>, rating_window: Option<u32>, ghost_offer: Option<DuelGhostOffer>, chaos: Option<DuelChaosState> });

model!(DuelChaosCard { id: String, kind: DuelCardKind, allowed_target_ids: Vec<String>, used_at: Option<String>, target_id: Option<String> });
model!(DuelChaosState { starts_at: String, ends_at: String, swapped_board_id: String, cards: Vec<DuelChaosCard>, my_slo_seconds: f64, opponent_slo_seconds: f64 });
model!(DuelGhostOffer {
    id: String,
    rating: f64
});
model!(DailyQueue { items: Vec<DailyAdmin> });
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DailyAdmin {
    pub date: String,
    pub status: DailyStatus,
    #[schema(value_type = Option<LevelSchema>)]
    pub level_spec: Option<LevelSpec>,
    pub texts: BTreeMap<String, Value>,
    pub source: DailySource,
    pub generation: BTreeMap<String, Value>,
}
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DailyOverrideRequest {
    #[schema(value_type = LevelSchema)]
    pub level_spec: LevelSpec,
    #[schema(value_type = BTreeMap<String, LevelTextSchema>)]
    pub texts: BTreeMap<String, LevelText>,
    #[schema(value_type = BoardSchema)]
    pub reference_board: BoardSnapshot,
    #[schema(value_type = BoardSchema)]
    pub naive_board: BoardSnapshot,
    #[serde(default)]
    #[schema(value_type = Vec<BoardCheckpointSchema>)]
    pub reference_checkpoints: Vec<BoardCheckpoint>,
    #[serde(default)]
    #[schema(value_type = Vec<BoardCheckpointSchema>)]
    pub naive_checkpoints: Vec<BoardCheckpoint>,
}
model!(ModerationFlag { id: String, subject_kind: String, subject_id: String, reason: String, scores: BTreeMap<String, f64>, status: String, details: BTreeMap<String, Value> });
model!(ModerationQueue { items: Vec<ModerationFlag>, next_cursor: Option<String> });
model!(ModerationResolve {
    action: ModerationAction,
    reason: String
});
model!(Flags { values: BTreeMap<String, Value> });

macro_rules! enumeration {
    ($name:ident { $($variant:ident),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, Serialize, Deserialize, ToSchema)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($variant),+ }
    };
}
enumeration!(MfaMethod { Totp, Recovery });
enumeration!(StepUpMethod {
    Totp,
    Passkey,
    Email
});
enumeration!(UserRole { Player, Admin });
enumeration!(RunMode {
    Practice,
    Ranked,
    Daily,
    Duel,
    Challenge
});
enumeration!(HintSource { Coach, Offline });
enumeration!(PracticeReason {
    DayEnded,
    AlreadyRanked
});
enumeration!(ShareKind {
    Run,
    Daily,
    Board,
    Profile
});
enumeration!(FeedbackKind { Bug, Content, Idea });
enumeration!(BoardKind {
    Sandbox,
    Level,
    Room,
    Duel
});
enumeration!(DocRole { Editor, Viewer });
enumeration!(RoomRole {
    Owner,
    Editor,
    Viewer
});
enumeration!(ChatStatus { Ok, Hidden });
enumeration!(DuelMode { Live, Chaos });
enumeration!(DuelRatingStatus {
    Pending,
    Review,
    Rated,
    Unranked
});
enumeration!(DuelPhase {
    Building,
    Chaos,
    Judging,
    Finished
});
enumeration!(DuelCardKind {
    KillZone,
    SpikeTraffic,
    LinkLatency200ms
});
enumeration!(DuelStatus {
    Queued,
    Building,
    Judging,
    Finished,
    Cancelled
});
enumeration!(DailyStatus {
    Draft,
    Validated,
    Ready,
    Published,
    Failed
});
enumeration!(DailySource {
    Llm,
    Reserve,
    Manual
});
enumeration!(ModerationAction {
    Allow,
    Hide,
    Mute,
    Ban
});
enumeration!(OembedKind { Rich });

/// The server never sends an opponent board on this channel.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum DuelEvent {
    State(DuelState),
    Queued {
        rating_window: u32,
        queued_at: String,
    },
    Matched(Duel),
    GhostOffered {
        ghost_id: String,
        rating: f64,
    },
    Started {
        duel_id: String,
        level_ref: String,
        ends_at: String,
    },
    Meters(DuelMeters),
    Judging {
        duel_id: String,
    },
    Finished(Duel),
    Cancelled {
        reason: String,
    },
    Error(cogore_common::error::Problem),
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum DuelCommand {
    AcceptGhost { ghost_id: String },
    Submit { run_id: String },
    Chaos { card_id: String, target_id: String },
    Ping,
}

/// Room messages are separate from binary Yjs sync updates.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum RoomEvent {
    State {
        #[serde(flatten)]
        #[schema(value_type = RoomStateSchema)]
        state: Box<RoomState>,
    },
    DriverChanged {
        user_id: Option<String>,
    },
    RunControl {
        actor_id: String,
        #[schema(value_type = RoomCommandSchema)]
        command: RoomCommand,
    },
    Chat(ChatMessage),
    MemberJoined(RoomMember),
    MemberRoleChanged(RoomMember),
    MemberLeft {
        user_id: String,
    },
    RunStarted {
        run_id: String,
        started_at: String,
    },
    Closed,
}

// Account recovery tokens have a narrow scope. They are not sessions.
model!(RecoveryWait {
    recovery_token: String,
    eligible_at: String,
    expires_at: String
});
model!(RecoveryStatus {
    state: RecoveryState,
    eligible_at: String,
    expires_at: String
});
model!(RecoveryStatusRequest {
    recovery_token: String
});
model!(RecoveryFinishStart {
    recovery_token: String,
    turnstile: String,
    #[schema(value_type=String)]
    locale: cogore_content::Locale
});
model!(RecoveryFinish {
    recovery_token: String,
    code: String
});
model!(RecoveryCancel {
    cancel_token: String
});
model!(PasskeySignup {
    locale: String,
    turnstile: String,
    /// The sign-up answer "I am 16 or older". A passkey sign-up needs it.
    #[serde(default, skip_serializing_if = "Option::is_none")] #[schema(required = false)] age_confirmed: Option<bool>
});
model!(PendingMfa {
    pending_token: String
});
model!(MfaPasskeyFinish {
    pending_token: String,
    challenge_id: String,
    credential: Value
});
model!(StepUpEmailStart { turnstile: String });
model!(KeyBinding {
    key: String,
    shift: bool,
    alt: bool,
    mod_key: bool
});
model!(PublicProfile {
    id: String, handle: String, display_name: String, country: Option<String>,
    avatar_url: Option<String>, rev: String, created_at: String,
    progression: Progression, recent_runs: Vec<RunSummary>
});
model!(Progression {
    xp: u64, rev: String, worlds_passed: u8, concepts: Vec<ConceptMastery>,
    review_queue: Vec<ReviewItem>, marks: Vec<Mark>, streak: Streak, stats: PlayerStats,
    /// RET-16: the latest season standing. Public profiles show final standings only.
    season: Option<SeasonStanding>
});
model!(SeasonStanding {
    season: u32,
    starts_on: String,
    ends_on: String,
    /// The mean of the best 20 Daily percentiles: 0 is first, 100 is last.
    score: f64,
    rank: u32,
    players: u32,
    /// Days with a ranked Daily pass in the season.
    days: u32,
    /// ceil(rank / players x 100), at least 1.
    top_percent: u32,
    /// The season ended. This standing does not change.
    final_standing: bool
});
model!(WeeklyGoal {
    /// 3 or 5 active days. Null is off.
    days: Option<u8>,
    /// Monday of this UTC week.
    week_start: String,
    active_days: u32,
    /// UTC dates of this week with a verified pass.
    active: Vec<String>,
    met: bool
});
model!(WeeklyGoalSet {
    /// 3, 5 or null (off).
    days: Option<u8>
});
model!(Rival {
    user_id: String,
    handle: String
});
model!(Rivals { items: Vec<Rival> });
model!(RivalsSet {
    /// Up to 3 friend account IDs. An empty list removes all rivals.
    user_ids: Vec<String>
});
model!(RivalResult {
    user_id: String,
    handle: String,
    cost_usd_month: f64,
    p99_ms: f64,
    parts: u32,
    run_id: String
});
model!(LevelRivals {
    level_ref: String,
    /// The caller's best. Null when the caller has not passed the level.
    me: Option<RivalResult>,
    /// Rivals that passed the level. Empty when the caller has not passed it.
    items: Vec<RivalResult>
});
model!(ConceptMastery {
    concept_id: String,
    mastery: f64,
    updated_at: String
});
model!(ReviewItem {
    concept_id: String,
    level_ref: String,
    mastery: f64
});
model!(Mark {
    id: String,
    earned_at: String
});
model!(Streak {
    current: u32,
    /// The best streak.
    longest: u32,
    freezes: u8, last_pass_date: Option<String>,
    /// RET-02: the length of the streak that ended. Null while a streak runs or when none ended.
    ended_at: Option<u32>,
    /// RET-02: a freeze covered the last gap, now or before the last pass.
    freeze_used: bool
});
model!(PlayerStats {
    levels_passed: u32,
    stars: u32,
    daily_passes: u32,
    duel_wins: u32,
    duel_losses: u32
});
model!(RunSummary {
    id: String,
    level_ref: String,
    stars: u8,
    score: u32,
    cost_usd_month: f64,
    p99_ms: f64,
    parts: u32,
    created_at: String
});
model!(Friend { user_id: String, handle: String, display_name: String, avatar_url: Option<String> });
model!(Friends { items: Vec<Friend>, next_cursor: Option<String> });
model!(FriendRequestCreate { handle: String, #[serde(default)] expected_user_id: Option<String> });
model!(FriendRequest {
    id: String,
    from: Friend,
    to: Friend,
    created_at: String
});
model!(FriendRequests { incoming: Vec<FriendRequest>, outgoing: Vec<FriendRequest> });
model!(League { id: String, tier: LeagueTier, starts_at: String, ends_at: String, members: Vec<LeagueMember> });
model!(LeagueMember {
    user_id: String,
    handle: String,
    xp: u64,
    rank: u8,
    movement: LeagueMovement
});
model!(LeagueMemberships { current: Option<League>, previous: Vec<League>, next_cursor: Option<String> });
model!(RoomJoin {
    invite_code: String
});
model!(RoomMemberRole { role: DocRole });
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DuelReplay {
    pub duel_id: String,
    #[serde(with = "cogore_content::seed")]
    #[schema(value_type = String)]
    pub burn_in_seed: u64,
    pub players: Vec<PlayerReplay>,
}
model!(PlayerReplay {
    user_id: String,
    replay: GhostReplay
});
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GhostReplay {
    pub content_version: Option<String>,
    pub run_id: String,
    pub level_ref: String,
    #[serde(with = "cogore_content::seed")]
    #[schema(value_type = String)]
    pub seed: u64,
    pub duration_ms: u64,
    pub frames: Vec<BuildFrame>,
    #[schema(value_type = Option<ReportSchema>)]
    pub report: Option<TestReport>,
    pub invalid_input: Option<ReplayInvalidInput>,
    #[schema(value_type = Vec<EventSchema>)]
    pub injected_events: Vec<cogore_content::Event>,
    pub simulation_seconds: Option<f64>,
}
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(untagged)]
pub enum RunReplay {
    Ghost(GhostReplay),
    Challenge(ChallengeReplay),
}
model!(ReplayInvalidInput {
    code: ReplayInvalidCode,
    message: String
});
enumeration!(ReplayInvalidCode { InvalidBoard });
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BuildFrame {
    pub at_ms: u64,
    #[schema(value_type = BoardSchema)]
    pub board: BoardSnapshot,
}
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UserLevelCreate {
    #[schema(value_type = LevelSchema)]
    pub level: LevelSpec,
    pub locale: String,
    #[schema(value_type = LevelTextSchema)]
    pub text: LevelText,
    #[schema(value_type = BoardSchema)]
    pub reference_board: BoardSnapshot,
    #[schema(value_type = BoardSchema)]
    pub naive_board: BoardSnapshot,
    pub turnstile: Option<String>,
}
model!(UserLevelReceipt { id: String, status: UserLevelStatus, review_token: String, url: Option<String> });
model!(UserLevelReview { id: String, status: UserLevelStatus, issues: Vec<String>, url: Option<String> });
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UserLevel {
    pub id: String,
    #[schema(value_type = LevelSchema)]
    pub level: LevelSpec,
    pub locale: String,
    #[schema(value_type = LevelTextSchema)]
    pub text: LevelText,
    pub par_cost: f64,
    pub par_p99: f64,
    pub par_parts: u32,
}
model!(UserLevelList { items: Vec<UserLevelReview>, next_cursor: Option<String> });
model!(PushSubscription { endpoint: String, expiration_time: Option<u64>, keys: PushKeys });
model!(PushKeys {
    p256dh: String,
    auth: String
});
model!(PushRegistration { id: String });
model!(PushKey { public_key: String });
model!(ReportCreate {
    subject_kind: ReportSubject,
    subject_id: String,
    reason: String
});

pub use cogore_sync::room::{RoomCommand, RoomState};

enumeration!(RecoveryState {
    Waiting,
    Ready,
    Complete,
    Cancelled,
    Expired
});
enumeration!(RoutingStyle {
    Trace,
    Orthogonal,
    Direct
});
enumeration!(LeagueMovement {
    Promoted,
    Held,
    Relegated,
    Pending
});
enumeration!(UserLevelStatus {
    Pending,
    Published,
    Rejected
});
enumeration!(ReportSubject {
    Profile,
    Room,
    ChatMessage,
    UserLevel
});
#[derive(Clone, Copy, Debug, Serialize, Deserialize, ToSchema)]
pub enum LeagueTier {
    #[serde(rename = "2-layer")]
    Layer2,
    #[serde(rename = "4-layer")]
    Layer4,
    #[serde(rename = "6-layer")]
    Layer6,
    #[serde(rename = "8-layer")]
    Layer8,
    #[serde(rename = "10-layer")]
    Layer10,
    #[serde(rename = "12-layer")]
    Layer12,
    #[serde(rename = "16-layer")]
    Layer16,
    #[serde(rename = "20-layer")]
    Layer20,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guest_board_share_needs_no_server_board_or_account_id() {
        let value = serde_json::json!({
            "kind": "board",
            "source": {
                "type": "snapshot",
                "title": "Two servers",
                "levelRef": null,
                "snapshot": { "parts": [], "connections": [], "zones": [] }
            }
        });
        let request: ShareCreate = serde_json::from_value(value).unwrap();
        assert!(matches!(
            request,
            ShareCreate::Board {
                source: BoardShareSource::Snapshot { .. },
                ..
            }
        ));
        let invalid = serde_json::json!({ "kind": "board", "source": { "type": "saved" } });
        assert!(serde_json::from_value::<ShareCreate>(invalid).is_err());
    }

    #[test]
    fn snapshot_share_schema_matches_its_camel_case_wire_fields() {
        let source = RunShareSource::Snapshot {
            level_ref: "light-07".into(),
            board: Box::default(),
            seed: 7,
            path_selection: Some(
                serde_json::from_value(serde_json::json!({"controls":[]})).unwrap(),
            ),
            answer: None,
            hint_tier: 3,
            checkpoints: vec![],
            lab: None,
        };
        let wire = serde_json::to_value(source).unwrap();
        let document = crate::openapi::document();
        let schema = document["components"]["schemas"]["RunShareSource"]["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .find(|variant| variant["properties"].get("board").is_some())
            .unwrap();
        let properties = schema["properties"].as_object().unwrap();
        assert_eq!(
            wire.as_object().unwrap().keys().collect::<Vec<_>>(),
            properties.keys().collect::<Vec<_>>()
        );
        assert_eq!(wire["hintTier"], 3);
        assert_eq!(wire["pathSelection"], serde_json::json!({"controls":[]}));
        assert_eq!(properties["hintTier"]["maximum"], 3);
        assert!(!properties.contains_key("hint_tier"));
        assert!(!properties.contains_key("path_selection"));
    }

    #[test]
    fn share_seed_and_legacy_preferences_keep_their_values() {
        for seed in [0, u64::MAX] {
            let source = RunShareSource::Snapshot {
                level_ref: "signal-01".into(),
                board: Box::default(),
                seed,
                path_selection: None,
                answer: None,
                hint_tier: 0,
                checkpoints: vec![],
                lab: None,
            };
            let value = serde_json::to_value(source).unwrap();
            assert_eq!(value["seed"], seed.to_string());
            let RunShareSource::Snapshot { seed: actual, .. } =
                serde_json::from_value(value).unwrap()
            else {
                panic!("wrong share source")
            };
            assert_eq!(actual, seed);
        }
        let mut value =
            serde_json::to_value(crate::handlers::account::default_preferences()).unwrap();
        value.as_object_mut().unwrap().remove("vibration");
        let prefs: Preferences = serde_json::from_value(value).unwrap();
        assert!(prefs.vibration);
        assert!(!prefs.sound);
    }

    #[test]
    fn run_seed_keeps_all_bits_and_rejects_overflow() {
        let run = RunRequest {
            level_ref: "signal-01".into(),
            board: BoardSnapshot::default(),
            seed: u64::MAX,
            mode: RunMode::Practice,
            path_selection: None,
            client_report: TestReport::default(),
            duration_ms: 0,
            edit_log: None,
            hint_tier: 0,
            answer: None,
            checkpoints: Vec::new(),
            edits: None,
            lab: None,
        };
        let mut value = serde_json::to_value(run).unwrap();
        assert_eq!(value["seed"], "18446744073709551615");
        assert_eq!(
            serde_json::from_value::<RunRequest>(value.clone())
                .unwrap()
                .seed,
            u64::MAX
        );
        value["seed"] = serde_json::json!("18446744073709551616");
        assert!(serde_json::from_value::<RunRequest>(value).is_err());
    }
}

pub(crate) fn path_selection<'de, D: serde::Deserializer<'de>>(
    decoder: D,
) -> Result<Option<cogore_content::path::PathSelection>, D::Error> {
    let raw = Box::<serde_json::value::RawValue>::deserialize(decoder)?;
    cogore_content::path::PathSelection::parse_json(raw.get().as_bytes())
        .map(Some)
        .map_err(serde::de::Error::custom)
}

#[cfg(test)]
mod path_selection_wire_tests {
    use super::*;
    #[derive(Deserialize)]
    struct Selection {
        #[serde(deserialize_with = "path_selection")]
        value: Option<cogore_content::path::PathSelection>,
    }
    #[test]
    fn exact_selection_numbers_are_checked_before_float_rounding() {
        for value in ["10.00000000000000000001", "1e-999", "-0", "null"] {
            let raw = format!(
                r#"{{"value":{{"controls":[{{"kind":"distance","controlId":"distance","valueUm":{value}}}]}}}}"#
            );
            assert!(serde_json::from_str::<Selection>(&raw).is_err(), "{value}");
        }
        let value: Selection = serde_json::from_str(
            r#"{"value":{"controls":[{"kind":"distance","controlId":"distance","valueUm":10.0}]}}"#,
        )
        .unwrap();
        assert!(value.value.is_some());
    }
}
