use crate::models::*;
use serde_json::{Value, json};
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(title = "Cogore API", version = "0.1.0", description = "Typed API contracts. The operation implementation state is listed in x-implementation."),
    paths(
        crate::routes::share_page,
        crate::routes::share_embed,
        crate::routes::share_locale_page,
        crate::routes::share_locale_embed,
        crate::routes::daily_short,
        crate::routes::daily_locale_short,
        crate::health,
        crate::ready,
        crate::handlers::stars::github_stars,
        crate::routes::email_start,
        crate::routes::email_verify,
        crate::routes::email_link,
        crate::routes::email_link_post,
        crate::routes::email_link_preview,
        crate::routes::recovery_cancel_session,
        crate::routes::recovery_finish_start,
        crate::routes::robots,
        crate::routes::auth_methods,
        crate::routes::github_start,
        crate::routes::github_callback,
        crate::routes::github_confirm,
        crate::routes::mfa_verify,
        crate::routes::passkey_login_start,
        crate::routes::passkey_login_finish,
        crate::routes::logout,
        crate::routes::logout_all,
        crate::routes::me,
        crate::routes::me_update,
        crate::routes::sessions,
        crate::routes::session_revoke,
        crate::routes::step_up,
        crate::routes::totp_setup,
        crate::routes::totp_confirm,
        crate::routes::totp_remove,
        crate::routes::passkeys,
        crate::routes::passkey_register_start,
        crate::routes::passkey_register_finish,
        crate::routes::passkey_remove,
        crate::routes::recovery_codes,
        crate::routes::identities,
        crate::routes::github_unlink,
        crate::routes::email_change_start,
        crate::routes::email_change_verify,
        crate::routes::export,
        crate::routes::account_delete,
        crate::routes::security_events,
        crate::routes::progress,
        crate::routes::challenge_progress,
        crate::routes::progress_claim,
        crate::handlers::discord::settings,
        crate::handlers::discord::link,
        crate::handlers::discord::callback,
        crate::handlers::discord::role,
        crate::handlers::discord::unlink,
        crate::handlers::discord::interactions,
        crate::handlers::telegram::settings,
        crate::handlers::telegram::link,
        crate::handlers::telegram::unlink,
        crate::handlers::telegram::webhook,
        crate::handlers::study::sync,
        crate::handlers::study::remove,
        crate::routes::run_submit,
        crate::routes::histograms,
        crate::routes::top_designs,
        crate::routes::daily_list,
        crate::routes::daily_player_result,
        crate::routes::daily_page,
        crate::routes::daily_number_page,
        crate::routes::daily_locale_page,
        crate::routes::daily_locale_number_page,
        crate::routes::daily_today,
        crate::routes::daily_archive,
        crate::routes::leaderboard,
        crate::routes::hint,
        crate::handlers::code::create,
        crate::handlers::code::read,
        crate::handlers::code::remove,
        crate::handlers::code::bundle,
        crate::handlers::code::debrief,
        crate::routes::share_create,
        crate::routes::share_preview_svg,
        crate::routes::share,
        crate::routes::oembed,
        crate::routes::feedback,
        crate::routes::client_error,
        crate::routes::board_create,
        crate::routes::boards,
        crate::routes::board_delete,
        crate::routes::board_claim,
        crate::routes::board_token,
        crate::routes::room_token,
        crate::routes::room_create,
        crate::routes::room,
        crate::routes::room_invite,
        crate::routes::room_close,
        crate::routes::chat_history,
        crate::routes::chat_send,
        crate::routes::duel_queue,
        crate::routes::duel_queue_leave,
        crate::routes::duel,
        crate::routes::duel_history,
        crate::routes::sync_socket,
        crate::routes::duel_socket,
        crate::routes::admin_daily_queue,
        crate::routes::admin_daily_regenerate,
        crate::routes::admin_daily_approve,
        crate::routes::admin_daily_override,
        crate::routes::admin_moderation,
        crate::routes::admin_moderation_resolve,
        crate::routes::admin_flags,
        crate::routes::admin_flags_update,
        crate::routes::recovery_start,
        crate::routes::recovery_verify,
        crate::routes::recovery_status,
        crate::routes::recovery_finish,
        crate::routes::recovery_cancel,
        crate::routes::passkey_signup_start,
        crate::routes::passkey_signup_finish,
        crate::routes::mfa_passkey_start,
        crate::routes::mfa_passkey_finish,
        crate::routes::step_up_email_start,
        crate::routes::step_up_passkey_start,
        crate::routes::step_up_passkey_finish,
        crate::routes::github_link_start,
        crate::routes::profile,
        crate::routes::public_profile_page_get,
        crate::routes::public_profile_preview_get,
        crate::routes::public_profile_page_head,
        crate::routes::public_profile_preview_head,

        crate::routes::progression,
        crate::routes::weekly_goal,
        crate::routes::weekly_goal_set,
        crate::routes::rivals,
        crate::routes::rivals_set,
        crate::routes::level_rivals,
        crate::routes::friends,
        crate::routes::friend_requests,
        crate::routes::friend_request_create,
        crate::routes::friend_request_accept,
        crate::routes::friend_request_remove,
        crate::routes::friend_remove,
        crate::routes::my_leagues,
        crate::routes::league,
        crate::routes::run,
        crate::routes::run_ghost,
        crate::routes::duel_replay,
        crate::routes::board,
        crate::routes::room_join,
        crate::routes::room_leave,
        crate::routes::room_member_role,
        crate::routes::room_member_remove,
        crate::routes::user_level_create,
        crate::routes::user_level,
        crate::routes::user_level_status,
        crate::routes::my_user_levels,
        crate::routes::push_key,
        crate::routes::push_subscribe,
        crate::routes::push_unsubscribe,
        crate::routes::report_create,
        crate::routes::unsubscribe_get,
        crate::routes::unsubscribe_head,
        crate::routes::unsubscribe_post,
        crate::routes::notice_settings,
        crate::routes::notice_enable,
        crate::routes::notices,
        crate::routes::notice_read
    ),
    components(schemas(DuelEvent, DuelState, DuelGhostOffer, DuelCommand, RoomEvent, RoomCommandSchema,RoomStateSchema)),
    tags((name = "auth"), (name = "account"), (name = "game"), (name = "sync"), (name = "rooms"), (name = "duels"), (name = "admin"))
)]
struct ApiDocument;

fn rewrite_refs(value: &mut Value) {
    match value {
        Value::Object(object) => {
            if let Some(Value::String(reference)) = object.get_mut("$ref") {
                *reference = reference.replace("#/$defs/", "#/components/schemas/");
            }
            for child in object.values_mut() {
                rewrite_refs(child);
            }
        }
        Value::Array(items) => {
            for child in items {
                rewrite_refs(child);
            }
        }
        _ => {}
    }
}

fn add_schema<T: schemars::JsonSchema>(document: &mut Value, name: &str) {
    let mut schema = serde_json::to_value(schemars::schema_for!(T)).expect("schema is JSON");
    rewrite_refs(&mut schema);
    if let Some(definitions) = schema.as_object_mut().unwrap().remove("$defs") {
        for (key, value) in definitions.as_object().unwrap() {
            document["components"]["schemas"][key] = value.clone();
        }
    }
    schema.as_object_mut().unwrap().remove("$schema");
    document["components"]["schemas"][name] = schema;
}

pub fn document() -> Value {
    let mut document = serde_json::to_value(ApiDocument::openapi()).expect("OpenAPI is JSON");
    add_schema::<cogore_content::BoardSnapshot>(&mut document, "BoardSnapshot");
    add_schema::<cogore_sim::report::TestReport>(&mut document, "TestReport");
    add_schema::<cogore_content::LevelSpec>(&mut document, "LevelSpec");
    add_schema::<cogore_content::LevelText>(&mut document, "LevelText");
    add_schema::<cogore_content::PlayerAnswer>(&mut document, "PlayerAnswer");
    add_schema::<cogore_content::path::PathSelection>(&mut document, "PathSelection");
    add_schema::<cogore_content::BoardCheckpoint>(&mut document, "BoardCheckpoint");
    add_schema::<cogore_content::LabSpec>(&mut document, "LabSpec");
    add_schema::<cogore_content::Event>(&mut document, "Event");
    add_schema::<cogore_sync::room::RoomCommand>(&mut document, "RoomCommand");
    add_schema::<cogore_sync::flush::FlushRequest>(&mut document, "FlushRequest");
    add_schema::<cogore_sync::flush::FlushAck>(&mut document, "FlushAck");
    add_schema::<cogore_sync::room::RoomState>(&mut document, "RoomState");
    add_schema::<cogore_llm::code_review::Level>(&mut document, "CodeLevel");
    add_schema::<cogore_llm::code_review::SourceFile>(&mut document, "CodeFile");
    add_schema::<cogore_llm::code_review::Question>(&mut document, "CodeQuestion");
    add_schema::<cogore_llm::code_review::Answer>(&mut document, "CodeAnswer");
    add_schema::<cogore_llm::code_review::Feedback>(&mut document, "CodeFeedback");
    let manifest: Vec<Value> = serde_json::from_str(include_str!("../contract-routes.json"))
        .expect("route manifest is JSON");
    for route in manifest {
        let path = if route["path"] == "/robots.txt" || route["tag"] == "public-pages" {
            route["path"].as_str().expect("path").to_owned()
        } else {
            format!("/v1{}", route["path"].as_str().expect("path"))
        };
        let method = route["method"].as_str().expect("method");
        document["paths"][&path][method]["x-implementation"] = route["implementation"].clone();
    }
    document["servers"] = json!([{ "url": "https://api.cogore.com", "description": "Production" }, { "url": "http://localhost:8080", "description": "Local development" }]);
    document["components"]["securitySchemes"] = json!({
        "session": { "type": "apiKey", "in": "cookie", "name": "cg_session" },
        "documentToken": { "type": "apiKey", "in": "header", "name": "Sec-WebSocket-Protocol", "description":"cogore.v1, <token>. Echo only cogore.v1." },
        "duelTicket": { "type": "apiKey", "in": "query", "name": "ticket" },
        "reviewToken": { "type": "apiKey", "in": "query", "name": "token" }
    });
    document["x-cogore-sync"] = json!({
        "protocol": "y-protocols", "webSocketProtocol": "cogore.v1", "tokenTransport": "Sec-WebSocket-Protocol", "encoding": "binary", "messageTypes": { "sync": 0, "awareness": 1, "roomEvent": 4, "roomCommand": 5, "flushRequest": 6, "flushAck": 7 },
        "maxUpdateBytes": 262144, "maxDocumentBytes": 2097152,
        "maxUpdatesPerSecond": 50, "tokenLifetimeSeconds": 600,
        "flushBarrier": "Request is byte 6 and a nonzero big-endian u32 ID. Ack is byte 7, the same ID, and status byte 0 (stored) or 1 (causal gap). Requests use the ordered document socket. A causal gap requires reconnect and a new barrier. Disconnect, access loss, and a 10-second timeout reject the client wait.",
        "viewerWrites": "drop", "roomEventPayload": "UTF-8 JSON RoomEvent after a varuint message type of 4",
        "roomCommandPayload": "UTF-8 JSON RoomCommand after a varuint message type of 5",
        "roomControlRule": "Only the current driver can change run state. Viewers cannot take control. Step pauses first. Scrub is limited to ticks already executed. Start resumes an unchanged paused input or captures a new input.",
        "roomReconnect": "RoomEvent.state supplies the current driver, server clock, captured SimInput, run ID, playhead, speed, revision, and completed native report. Start accepts optional typed answer and lab; the server supplies level, seed, targets, and par.",
        "roomChat": "10 messages per 10 seconds per user. Hidden messages are private to their author and admins. A hidden chat event with empty text removes an already displayed message."
    });
    document
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_schema_refs_resolve() {
        let doc = document();
        fn visit(value: &Value, root: &Value) {
            if let Some(reference) = value.get("$ref").and_then(Value::as_str) {
                assert!(
                    root.pointer(reference.trim_start_matches('#')).is_some(),
                    "Unresolved schema: {reference}"
                );
            }
            match value {
                Value::Object(map) => map.values().for_each(|child| visit(child, root)),
                Value::Array(items) => items.iter().for_each(|child| visit(child, root)),
                _ => {}
            }
        }
        visit(&doc, &doc);
        assert!(doc["components"]["schemas"]["BoardSnapshot"]["properties"].is_object());
        assert!(doc["components"]["schemas"]["TestReport"]["properties"].is_object());
        for name in ["CodeFeedback", "CodeFile", "CodeQuestion", "CodeAnswer"] {
            assert!(
                doc["components"]["schemas"][name]["properties"].is_object(),
                "{name}"
            );
        }
        assert_eq!(
            doc["components"]["schemas"]["CodeLevel"]["enum"],
            serde_json::json!(["junior", "mid", "senior", "staff", "principal"])
        );
    }
}
