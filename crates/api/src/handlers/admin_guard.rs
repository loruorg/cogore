use crate::{
    AppState, RequestId,
    http::{self, Failure},
};
use axum::http::HeaderMap;
use cogore_auth::AuthSession;
use cogore_common::error::ApiError;

pub(crate) async fn admin(
    state: &AppState,
    headers: &HeaderMap,
    id: &RequestId,
) -> Result<AuthSession, Failure> {
    let actor = http::session(state, headers, id).await?;
    if actor.role != "admin" {
        return Err(Failure::new(ApiError::Forbidden, id));
    }
    state
        .auth
        .as_ref()
        .expect("auth exists")
        .require_step_up(&actor)
        .map_err(|e| Failure::auth(e, id))?;
    if !actor.mfa_ok || !matches!(actor.step_up_method.as_deref(), Some("totp" | "passkey")) {
        return Err(Failure::new(ApiError::StepUp, id));
    }
    Ok(actor)
}
