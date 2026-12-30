//! Route contracts. Feature handlers are not implemented in Phase 0.
use crate::{RequestId, models::*, problem_response};
use axum::{Extension, response::Response};
use cogore_common::error::{ApiError, Problem};

#[utoipa::path(
    post, path = "/v1/auth/email/start",
    tag = "auth",
    description = "Authorization: public. This route uses live storage and checks the stated access rule.",
    request_body = EmailStart,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 202, description = "Target response", body = Accepted), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn email_start(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/auth/email/verify",
    tag = "auth",
    description = "Authorization: public. This route uses live storage and checks the stated access rule.",
    request_body = EmailVerify,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 200, description = "Target response", body = AuthResult), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn email_verify(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/auth/email/link",
    tag = "auth",
    description = "Authorization: public. This route uses live storage and checks the stated access rule.",
    params(("t" = String, Query)),
    responses((status = 303, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn email_link(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/auth/methods",
    tag = "auth",
    description = "Authorization: public. The sign-in methods that the site can show. GitHub is on only when the API has GITHUB_CLIENT_ID and GITHUB_CLIENT_SECRET.",
    responses((status = 200, description = "Target response", body = AuthMethods), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn auth_methods(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/auth/github/start",
    tag = "auth",
    description = "Authorization: public. This route uses live storage and checks the stated access rule. A first sign-in makes an account only with age_confirmed=true; else the callback sends the browser to /signin/link#age=github. When GitHub sign-in is off, it answers 503 service.not_configured.",
    params(("return_to" = Option<String>, Query), ("age_confirmed" = Option<bool>, Query, description = "The sign-up answer: I am 16 or older.")),
    responses((status = 303, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem), (status = 503, description = "GitHub sign-in is off", body = Problem))
)]
pub async fn github_start(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/auth/github/callback",
    tag = "auth",
    description = "Authorization: public. GitHub sends the browser here. Each result is a redirect to the site: the return path, /signin/link#age=github for a new account, /signin/link#github=confirm when an account has the same email, or /signin/link#github=REASON. When GitHub sign-in is off, it answers 503 service.not_configured.",
    params(("code" = Option<String>, Query), ("state" = Option<String>, Query), ("error" = Option<String>, Query)),
    responses((status = 303, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem), (status = 503, description = "GitHub sign-in is off", body = Problem))
)]
pub async fn github_callback(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/auth/github/confirm",
    tag = "auth",
    description = "Authorization: public. Connect a GitHub account to the account with the same email, with the code from that email, and sign in.",
    request_body = GithubConfirm,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1; Origin must match the site")),
    responses((status = 200, description = "Target response", body = AuthResult), (status = 501, description = "Not implemented", body = Problem), (status = 400, description = "Invalid request", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem), (status = 503, description = "GitHub sign-in is off", body = Problem))
)]
pub async fn github_confirm(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/auth/2fa/verify",
    tag = "auth",
    description = "Authorization: public. This route uses live storage and checks the stated access rule.",
    request_body = MfaVerify,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 200, description = "Target response", body = AuthResult), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn mfa_verify(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/auth/passkey/login/start",
    tag = "auth",
    description = "Authorization: public. This route uses live storage and checks the stated access rule.",
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 200, description = "Target response", body = PasskeyChallenge), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn passkey_login_start(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/auth/passkey/login/finish",
    tag = "auth",
    description = "Authorization: public. This route uses live storage and checks the stated access rule.",
    request_body = PasskeyFinish,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 200, description = "Target response", body = AuthResult), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn passkey_login_finish(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/auth/logout",
    tag = "auth",
    description = "Authorization: session. This route uses live storage and checks the stated access rule.",
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 204, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn logout(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/auth/logout-all",
    tag = "auth",
    description = "Authorization: session. This route uses live storage and checks the stated access rule.",
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 204, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn logout_all(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me",
    tag = "account",
    description = "Authorization: session. This route uses live storage and checks the stated access rule.",
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = User), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn me(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    patch, path = "/v1/me",
    tag = "account",
    description = "Authorization: session. Profile identity stays local. Preferences are a partial merge. A notice false-to-true change returns notice.explicit_enable with no partial save; use the explicit generation-bound enable route. A held text change returns moderation.review_required until private admin review.",
    request_body = ProfilePatch,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = User), (status = 409, description = "Profile text is held, or notice.explicit_enable requires a separate enable action", body = Problem), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn me_update(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/sessions",
    tag = "account",
    description = "Authorization: session. This route uses live storage and checks the stated access rule.",
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = SessionList), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn sessions(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    delete, path = "/v1/me/sessions/{id}",
    tag = "account",
    description = "Authorization: session. This route uses live storage and checks the stated access rule.",
    params(("id" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 204, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn session_revoke(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/me/step-up",
    tag = "account",
    description = "Authorization: session. This route uses live storage and checks the stated access rule.",
    request_body = StepUp,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = StepUpResult), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn step_up(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/me/totp/setup",
    tag = "account",
    description = "Authorization: step_up. This route uses live storage and checks the stated access rule.",
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = TotpSetup), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn totp_setup(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/me/totp/confirm",
    tag = "account",
    description = "Authorization: step_up. This route uses live storage and checks the stated access rule.",
    request_body = Code,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = RecoveryCodes), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn totp_confirm(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    delete, path = "/v1/me/totp",
    tag = "account",
    description = "Authorization: step_up. This route uses live storage and checks the stated access rule.",
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 204, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn totp_remove(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/passkeys",
    tag = "account",
    description = "Authorization: session. This route uses live storage and checks the stated access rule.",
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = PasskeyList), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn passkeys(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/me/passkeys/register/start",
    tag = "account",
    description = "Authorization: step_up. This route uses live storage and checks the stated access rule.",
    request_body = PasskeyStart,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = PasskeyChallenge), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn passkey_register_start(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/me/passkeys/register/finish",
    tag = "account",
    description = "Authorization: step_up. This route uses live storage and checks the stated access rule.",
    request_body = PasskeyFinish,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 201, description = "Target response", body = PasskeyRegistration), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn passkey_register_finish(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    delete, path = "/v1/me/passkeys/{id}",
    tag = "account",
    description = "Authorization: step_up. This route uses live storage and checks the stated access rule.",
    params(("id" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 204, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn passkey_remove(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/me/recovery-codes/regenerate",
    tag = "account",
    description = "Authorization: step_up. This route uses live storage and checks the stated access rule.",
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = RecoveryCodes), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn recovery_codes(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/identities",
    tag = "account",
    description = "Authorization: session. This route uses live storage and checks the stated access rule.",
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = IdentityList), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn identities(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    delete, path = "/v1/me/identities/github",
    tag = "account",
    description = "Authorization: step_up. This route uses live storage and checks the stated access rule.",
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 204, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn github_unlink(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/me/email/change/start",
    tag = "account",
    description = "Authorization: step_up. This route uses live storage and checks the stated access rule.",
    request_body = EmailChange,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 202, description = "Target response", body = Accepted), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn email_change_start(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/me/email/change/verify",
    tag = "account",
    description = "Authorization: step_up. This route uses live storage and checks the stated access rule.",
    request_body = EmailVerify,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = Accepted), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn email_change_verify(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/export",
    tag = "account",
    description = "Authorization: step_up. This route uses live storage and checks the stated access rule. The JSON holds every personal field from the column allow-list in docs/privacy/data-inventory.md.",
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = Export), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn export(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    delete, path = "/v1/me",
    tag = "account",
    description = "Authorization: step_up. This route uses live storage and checks the stated access rule.",
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 202, description = "Target response", body = Deletion), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn account_delete(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/security-events",
    tag = "account",
    description = "Authorization: session. This route uses live storage and checks the stated access rule.",
    params(("cursor" = Option<String>, Query)),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = SecurityEvents), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn security_events(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/progress",
    tag = "game",
    description = "Authorization: session. This route uses live storage and checks the stated access rule.",
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = Progress), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn progress(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/challenges/{id}",
    tag = "game",
    description = "Authorization: session. Read one owned challenge attempt. No query returns the latest attempt for the current pack. Historical attempts have current=false. Local guest progress grants no account authority.",
    params(("id" = String, Path), ("attemptId" = Option<String>, Query, description = "Canonical UUID of an owned attempt.")),
    security(("session" = [])),
    responses((status = 200, description = "Owned progress, or null when no current attempt exists", body = Option<ChallengeProgress>), (status = 400, description = "Invalid query", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 404, description = "Challenge or owned attempt not found", body = Problem), (status = 503, description = "Storage unavailable", body = Problem))
)]
pub async fn challenge_progress(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/me/progress/claim",
    tag = "game",
    description = "Authorization: session. This route uses live storage and checks the stated access rule.",
    request_body = ProgressClaim,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = Progress), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn progress_claim(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/runs",
    tag = "game",
    description = "Authorization: optional. This route uses live storage and checks the stated access rule.",
    request_body = RunRequest,
    params(("Idempotency-Key" = Option<String>, Header, description = "Optional 1-128 visible ASCII bytes. Requires a signed-in user. Required in challenge mode. The same key and input return the stored response; changed input returns 409 request.idempotency_conflict."), ("Challenge-Attempt" = Option<String>, Header, description = "Canonical attempt UUID. Required in challenge mode."), ("Content-Version" = Option<String>, Header, description = "Exact content pack version. Required in challenge mode."), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 409, description = "Report mismatch, idempotency conflict, challenge.changed or challenge.version", body = Problem), (status = 201, description = "Target response", body = RunResponse), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn run_submit(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/levels/{id}/histograms",
    tag = "game",
    description = "Authorization: public. This route uses live storage and checks the stated access rule.",
    params(("id" = String, Path)),
    responses((status = 200, description = "Target response", body = Histograms), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn histograms(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/levels/{id}/top",
    tag = "game",
    description = "Authorization: passed_level. This route uses live storage and checks the stated access rule.",
    params(("id" = String, Path), ("cursor" = Option<String>, Query)),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = TopDesigns), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn top_designs(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/daily/today",
    tag = "game",
    description = "Authorization: public. This route uses live storage and checks the stated access rule.",
    responses((status = 200, description = "Target response", body = Daily), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn daily_today(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/daily/{n}",
    tag = "game",
    description = "Authorization: public. This route uses live storage and checks the stated access rule.",
    params(("n" = u32, Path)),
    responses((status = 200, description = "Target response", body = Daily), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn daily_archive(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/leaderboards/{scope}",
    tag = "game",
    description = "Authorization: public. This route uses live storage and checks the stated access rule.",
    params(("scope" = String, Path), ("period" = Option<String>, Query), ("cursor" = Option<String>, Query), ("friends" = Option<u8>, Query), ("country" = Option<String>, Query, description = "Two uppercase country letters; applied before rank numbering")),
    responses((status = 200, description = "Target response", body = Leaderboard), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn leaderboard(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/hints",
    tag = "game",
    description = "Authorization: optional. This route is implemented. Provider failures use authored hints or private review where applicable.",
    request_body = HintRequest,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 200, description = "Target response", body = Hint), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn hint(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/shares",
    tag = "game",
    description = "Authorization: optional. Guests need Turnstile. The server verifies run values. Limit: 30 per user or guest IP per hour. Cards use given boards. Retry 503 with Retry-After while the bounded fallback is prepared.",
    request_body = ShareCreate,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 201, description = "Share response", body = Share), (status = 503, description = "Service or safe fallback is not ready; retry after the response header", body = Problem, content_type = "application/problem+json"), (status = 404, description = "Not found or private", body = Problem), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn share_create(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/shares/{id}",
    tag = "game",
    description = "Authorization: public link. Full designs and reports require the owner, an exact-version verified pass, or a closed daily. Safe result numbers and given boards remain visible. Unlisted shares have public=false.",
    params(("id" = String, Path)),
    responses((status = 200, description = "Share response", body = Share), (status = 503, description = "Service or safe fallback is not ready; retry after the response header", body = Problem, content_type = "application/problem+json"), (status = 404, description = "Not found or private", body = Problem), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn share(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/oembed",
    tag = "game",
    description = "Authorization: public share or lab only. Accept configured site share, lab and embed URLs, optional locale prefix for shares, format=json, and size bounds. Private shares return 404.",
    params(("url" = String, Query), ("maxwidth" = Option<u32>, Query), ("maxheight" = Option<u32>, Query), ("format" = Option<String>, Query)),
    responses((status = 200, description = "Share response", body = Oembed), (status = 503, description = "Service or safe fallback is not ready; retry after the response header", body = Problem, content_type = "application/problem+json"), (status = 404, description = "Not found or private", body = Problem), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn oembed(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/feedback",
    tag = "game",
    description = "Authorization: optional. This route is implemented. Provider failures use authored hints or private review where applicable.",
    request_body = FeedbackCreate,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 201, description = "Target response", body = Created), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn feedback(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/client-errors",
    tag = "game",
    description = "Authorization: public. Phase 0 returns 501. The success response is the target contract.",
    request_body = ClientError,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 202, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn client_error(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/boards",
    tag = "sync",
    description = "Authorization: session. Uses the authenticated document service with durable storage.",
    request_body = BoardCreate,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 201, description = "Target response", body = Board), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn board_create(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/boards",
    tag = "sync",
    description = "Authorization: session. Uses the authenticated document service with durable storage.",
    params(("cursor" = Option<String>, Query)),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = Boards), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn boards(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    delete, path = "/v1/boards/{id}",
    tag = "sync",
    description = "Authorization: owner. Uses the authenticated document service with durable storage.",
    params(("id" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 204, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn board_delete(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/boards/{id}/claim",
    tag = "sync",
    description = "Authorization: session. Uses the authenticated document service with durable storage.",
    request_body = BoardCreate,
    params(("id" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 201, description = "Target response", body = Board), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn board_claim(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/boards/{id}/token",
    tag = "sync",
    description = "Authorization: member. Uses the authenticated document service with durable storage.",
    params(("id" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = SyncToken), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn board_token(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/rooms/{id}/token",
    tag = "sync",
    description = "Authorization: member. Uses the authenticated document service with durable storage.",
    params(("id" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = SyncToken), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn room_token(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/rooms",
    tag = "rooms",
    description = "Authorization: session. This route is implemented. Room membership and roles are checked on each action. Held text stays private until review.",
    request_body = RoomCreate,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 201, description = "Success", body = Room), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn room_create(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/rooms/{id}",
    tag = "rooms",
    description = "Authorization: member. This route is implemented. Room membership and roles are checked on each action. Held text stays private until review.",
    params(("id" = String, Path)),
    security(("session" = [])),
    responses((status = 200, description = "Success", body = Room), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn room(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/rooms/{id}/invite",
    tag = "rooms",
    description = "Authorization: owner. This route is implemented. Room membership and roles are checked on each action. Held text stays private until review.",
    request_body = RoomInviteRequest,
    params(("id" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 201, description = "Success", body = RoomInvite), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn room_invite(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    delete, path = "/v1/rooms/{id}",
    tag = "rooms",
    description = "Authorization: owner. This route is implemented. Room membership and roles are checked on each action. Held text stays private until review.",
    params(("id" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 204, description = "Success"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn room_close(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/rooms/{id}/chat",
    tag = "rooms",
    description = "Authorization: member. This route is implemented. Room membership and roles are checked on each action. Held text stays private until review.",
    params(("id" = String, Path), ("cursor" = Option<String>, Query)),
    security(("session" = [])),
    responses((status = 200, description = "Success", body = ChatHistory), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn chat_history(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/rooms/{id}/chat",
    tag = "rooms",
    description = "Authorization: member. This route is implemented. Room membership and roles are checked on each action. Held text stays private until review.",
    request_body = ChatCreate,
    params(("id" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 201, description = "Success", body = ChatMessage), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn chat_send(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/duels/queue",
    tag = "duels",
    description = "Authorization: session. Live and Chaos duel flows use scoped tickets, server phase times, and stored native results.",
    request_body = DuelQueueRequest,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 202, description = "Target response", body = DuelTicket), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn duel_queue(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    delete, path = "/v1/duels/queue",
    tag = "duels",
    description = "Authorization: session. Implemented with session and ownership checks.",
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 204, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn duel_queue_leave(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/duels/{id}",
    tag = "duels",
    description = "Authorization: participant. Implemented with session and ownership checks.",
    params(("id" = String, Path)),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = Duel), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn duel(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/duels",
    tag = "duels",
    description = "Authorization: session. Implemented with session and ownership checks.",
    params(("cursor" = Option<String>, Query)),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = DuelHistory), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn duel_history(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/sync/{docId}",
    tag = "sync",
    description = "Authorization: doc_token. Uses the authenticated document service with durable storage.",
    params(("docId" = String, Path), ("Sec-WebSocket-Protocol" = String, Header, description="cogore.v1, followed by the document token; server echoes only cogore.v1")),
    security(("documentToken" = [])),
    responses((status = 101, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn sync_socket(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/duel",
    tag = "duels",
    description = "Authorization: duel_ticket. Live and Chaos duel flows use scoped tickets, server phase times, and stored native results.",
    params(("ticket" = String, Query)),
    security(("duelTicket" = [])),
    responses((status = 101, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn duel_socket(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/admin/daily/queue",
    tag = "admin",
    description = "Authorization: admin_step_up. This route is implemented. Provider failures use authored hints or private review where applicable.",
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = DailyQueue), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn admin_daily_queue(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/admin/daily/{date}/regenerate",
    tag = "admin",
    description = "Authorization: admin_step_up. This route is implemented. Provider failures use authored hints or private review where applicable.",
    params(("date" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 202, description = "Target response", body = Accepted), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn admin_daily_regenerate(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/admin/daily/{date}/approve",
    tag = "admin",
    description = "Authorization: admin_step_up. This route is implemented. Provider failures use authored hints or private review where applicable.",
    params(("date" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = Accepted), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn admin_daily_approve(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    put, path = "/v1/admin/daily/{date}",
    tag = "admin",
    description = "Authorization: admin_step_up. This route is implemented. Provider failures use authored hints or private review where applicable.",
    request_body = DailyOverrideRequest,
    params(("date" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = DailyAdmin), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn admin_daily_override(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/admin/moderation",
    tag = "admin",
    description = "Authorization: admin_step_up. This route is implemented. Provider failures use authored hints or private review where applicable.",
    params(("cursor" = Option<String>, Query)),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = ModerationQueue), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn admin_moderation(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/admin/moderation/{id}/resolve",
    tag = "admin",
    description = "Authorization: admin_step_up. This route is implemented. Provider failures use authored hints or private review where applicable.",
    request_body = ModerationResolve,
    params(("id" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = Accepted), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn admin_moderation_resolve(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/admin/flags",
    tag = "admin",
    description = "Authorization: admin_step_up. Phase 0 returns 501. The success response is the target contract.",
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = Flags), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn admin_flags(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    put, path = "/v1/admin/flags",
    tag = "admin",
    description = "Authorization: admin_step_up. Phase 0 returns 501. The success response is the target contract.",
    request_body = Flags,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = Flags), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn admin_flags_update(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/auth/recovery/start",
    tag = "auth",
    description = "Authorization: public. This route uses live storage and checks the stated access rule. Always return the same accepted response. Send a recovery-purpose code, not a sign-in code.",
    request_body = EmailStart,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 202, description = "Target response", body = Accepted), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn recovery_start(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/auth/recovery/verify",
    tag = "auth",
    description = "Authorization: public. This route uses live storage and checks the stated access rule. A valid single-use code starts a 72-hour wait and sends notices. The returned token is limited to recovery status and completion.",
    request_body = EmailVerify,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 202, description = "Target response", body = RecoveryWait), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn recovery_verify(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/auth/recovery/status",
    tag = "auth",
    description = "Authorization: recovery_token. This route uses live storage and checks the stated access rule.",
    request_body = RecoveryStatusRequest,
    params(("X-Cogore-CSRF" = String, Header, description="Required value: 1")),
    responses((status = 200, description = "Target response", body = RecoveryStatus), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn recovery_status(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/auth/recovery/finish",
    tag = "auth",
    description = "Authorization: public. This route uses live storage and checks the stated access rule. Reject before the 72-hour deadline or after cancellation. Completion is single-use and rotates sessions.",
    request_body = RecoveryFinish,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 200, description = "Target response", body = AuthResult), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn recovery_finish(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/auth/recovery/cancel",
    tag = "auth",
    description = "Authorization: public. This route uses live storage and checks the stated access rule. The notice email carries a separate single-use cancellation token. Never use the token as a session.",
    request_body = RecoveryCancel,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 204, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn recovery_cancel(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/auth/passkey/register/start",
    tag = "auth",
    description = "Authorization: public. This route uses live storage and checks the stated access rule. Create a new passkey-first account without requiring an email address.",
    request_body = PasskeySignup,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 200, description = "Target response", body = PasskeyChallenge), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn passkey_signup_start(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/auth/passkey/register/finish",
    tag = "auth",
    description = "Authorization: public. This route uses live storage and checks the stated access rule.",
    request_body = PasskeyFinish,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 201, description = "Target response", body = AuthResult), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn passkey_signup_finish(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/auth/2fa/passkey/start",
    tag = "auth",
    description = "Authorization: public. This route uses live storage and checks the stated access rule.",
    request_body = PendingMfa,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 200, description = "Target response", body = PasskeyChallenge), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn mfa_passkey_start(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/auth/2fa/passkey/finish",
    tag = "auth",
    description = "Authorization: public. This route uses live storage and checks the stated access rule.",
    request_body = MfaPasskeyFinish,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 200, description = "Target response", body = AuthResult), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn mfa_passkey_finish(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/me/step-up/email/start",
    tag = "account",
    description = "Authorization: session. This route uses live storage and checks the stated access rule. Available only when no second factor is enabled. Send a separate step-up-purpose code to the verified account email.",
    request_body = StepUpEmailStart,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 202, description = "Target response", body = Accepted), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn step_up_email_start(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/me/step-up/passkey/start",
    tag = "account",
    description = "Authorization: session. This route uses live storage and checks the stated access rule.",
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = PasskeyChallenge), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn step_up_passkey_start(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/me/step-up/passkey/finish",
    tag = "account",
    description = "Authorization: session. This route uses live storage and checks the stated access rule.",
    request_body = PasskeyFinish,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = StepUpResult), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn step_up_passkey_finish(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/identities/github/start",
    tag = "account",
    description = "Authorization: step_up. This route uses live storage and checks the stated access rule. Bind OAuth state and PKCE to the existing account. The callback must not switch accounts. When GitHub sign-in is off, it answers 503 service.not_configured.",
    params(("return_to" = Option<String>, Query)),
    security(("session" = [])),
    responses((status = 303, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem), (status = 503, description = "GitHub sign-in is off", body = Problem))
)]
pub async fn github_link_start(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/profiles/{handle}",
    tag = "game",
    description = "Authorization: public. This route uses live storage and checks the stated access rule. Private profiles return 404. The public response contains no email, identities, sessions, or settings.",
    params(("handle" = String, Path)),
    responses((status = 200, description = "Target response", body = PublicProfile), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn profile(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/progression",
    tag = "game",
    description = "Authorization: session. This route uses live storage and checks the stated access rule.",
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = Progression), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn progression(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/weekly-goal",
    tag = "game",
    description = "Authorization: session. RET-17: the weekly goal (off, 3 or 5 active days) and the active days of this UTC week (Monday start). Any verified pass makes a day active.",
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = WeeklyGoal), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn weekly_goal(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    put, path = "/v1/me/weekly-goal",
    tag = "game",
    description = "Authorization: session. RET-17: set the weekly goal to 3 or 5 days, or null for off. A new week starts with no penalty.",
    request_body = WeeklyGoalSet,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = WeeklyGoal), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn weekly_goal_set(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/rivals",
    tag = "game",
    description = "Authorization: session. RET-17: up to 3 rivals. Only current friends show; an ended friendship hides the rival.",
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = Rivals), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn rivals(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    put, path = "/v1/me/rivals",
    tag = "game",
    description = "Authorization: session. RET-17: replace the rivals with up to 3 different friends. An empty list removes all rivals.",
    request_body = RivalsSet,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = Rivals), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn rivals_set(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/levels/{id}/rivals",
    tag = "game",
    description = "Authorization: session. RET-18: the caller's best and the bests of rivals on one level. Rival rows show only when the caller passed the level too. Each row has a run ID for a ghost race.",
    params(("id" = String, Path)),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = LevelRivals), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn level_rivals(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/friends",
    tag = "game",
    description = "Private live list of active accepted friends; 50 items in UUID order with an exact UUID cursor. Public-profile opt-out does not remove the minimal accepted-friend identity. Private responses use no-store.",
    params(("cursor" = Option<String>, Query)),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = Friends), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 404, description = "No accessible account or pending request", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn friends(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/friend-requests",
    tag = "game",
    description = "Private incoming and outgoing pending requests; at most 100 per direction, oldest first then UUID. Deleted and banned accounts are excluded. Private responses use no-store.",
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = FriendRequests), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 404, description = "No accessible account or pending request", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn friend_requests(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/me/friend-requests",
    tag = "game",
    description = "A current session can request an exact active public handle. Optional expectedUserId must be a canonical UUID that still owns that handle; stale or reused targets return 404. Checked profile actions always send it. 30 attempts/hour and 100 pending requests per direction. Repeated pending requests return the same 201 result; crossed requests do not accept. Private responses use no-store.",
    request_body = FriendRequestCreate,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 201, description = "Target response", body = FriendRequest), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 404, description = "No accessible account or pending request", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn friend_request_create(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/me/friend-requests/{id}/accept",
    tag = "game",
    description = "Only the current recipient can accept. Account locks protect status/session checks, both friendship directions and removal of both pending directions. A consumed or foreign request returns 404. Private responses use no-store.",
    params(("id" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = Friend), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 404, description = "No accessible account or pending request", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn friend_request_accept(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    delete, path = "/v1/me/friend-requests/{id}",
    tag = "game",
    description = "Only a current participant can cancel or decline a pending request. Absent or foreign requests return 404. Private responses use no-store.",
    params(("id" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 204, description = "Target response"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 404, description = "No accessible account or pending request", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn friend_request_remove(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    delete, path = "/v1/me/friends/{userId}",
    tag = "game",
    description = "A current account removes both friendship directions atomically. An absent friendship returns 204. Private responses use no-store.",
    params(("userId" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 204, description = "Target response"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 404, description = "No accessible account or pending request", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn friend_remove(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/leagues",
    tag = "game",
    description = "Authorization: session. Phase 0 returns 501. The success response is the target contract.",
    params(("cursor" = Option<String>, Query)),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = LeagueMemberships), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn my_leagues(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/leagues/{id}",
    tag = "game",
    description = "Authorization: member. Phase 0 returns 501. The success response is the target contract.",
    params(("id" = String, Path)),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = League), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn league(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/runs/{id}",
    tag = "game",
    description = "Authorization: owner_or_shared_run. A private run requires its owner. Shared full reports require an exact-content-version verified pass or a closed daily. Public Share.result contains only safe scalar values. Duel results open after judgment. Invalid simulator input returns a validation problem; its replay retains the board and typed reason.",
    params(("id" = String, Path)),
    security((), ("session" = [])),
    responses((status = 200, description = "Target response", body = RunResponse), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn run(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/runs/{id}/ghost",
    tag = "game",
    description = "Authorization: owner_or_shared_run. Implemented with session and ownership checks. A shared ghost requires an exact-content-version verified pass or a closed daily. Its owner retains access. Unshared foreign runs return 404; locked shared runs return 403.",
    params(("id" = String, Path)),
    security((), ("session" = [])),
    responses((status = 200, description = "Target response", body = RunReplay), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn run_ghost(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/duels/{id}/replay",
    tag = "duels",
    description = "Authorization: finished_duel_participant. Implemented with session and ownership checks. Return both boards and the burn-in seed only after the duel ends.",
    params(("id" = String, Path)),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = DuelReplay), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn duel_replay(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/boards/{id}",
    tag = "sync",
    description = "Authorization: owner_or_room_member. Returns board metadata to its owner and current room members. Foreign, deleted and closed-room boards return 404. The response excludes document bytes and storage keys and uses Cache-Control: no-store.",
    params(("id" = String, Path)),
    security(("session" = [])),
    responses((status = 200, description = "Board metadata", body = Board), (status = 401, description = "Sign in required", body = Problem), (status = 404, description = "Board not available", body = Problem), (status = 429, description = "Rate limit", body = Problem), (status = 503, description = "Service not ready", body = Problem))
)]
pub async fn board(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/rooms/{id}/join",
    tag = "rooms",
    description = "Authorization: session. This route is implemented. Room membership and roles are checked on each action. Held text stays private until review. Validate the invite and the eight-member limit atomically.",
    request_body = RoomJoin,
    params(("id" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Success", body = Room), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn room_join(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    delete, path = "/v1/rooms/{id}/members/me",
    tag = "rooms",
    description = "Authorization: member. This route is implemented. Room membership and roles are checked on each action. Held text stays private until review. The owner must close the room instead of leaving it without an owner.",
    params(("id" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 204, description = "Success"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn room_leave(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    patch, path = "/v1/rooms/{id}/members/{userId}",
    tag = "rooms",
    description = "Authorization: owner. This route is implemented. Room membership and roles are checked on each action. Held text stays private until review.",
    request_body = RoomMemberRole,
    params(("id" = String, Path), ("userId" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 200, description = "Success", body = RoomMember), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn room_member_role(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    delete, path = "/v1/rooms/{id}/members/{userId}",
    tag = "rooms",
    description = "Authorization: owner. This route is implemented. Room membership and roles are checked on each action. Held text stays private until review.",
    params(("id" = String, Path), ("userId" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 204, description = "Success"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn room_member_remove(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/user-levels",
    tag = "game",
    description = "Authorization: optional. Phase 0 returns 501. The success response is the target contract. Validate reference and naive boards with the real simulator, then moderate text before publishing. Guests submit immutable levels, not cloud documents.",
    request_body = UserLevelCreate,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    responses((status = 202, description = "Target response", body = UserLevelReceipt), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn user_level_create(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/user-levels/{id}",
    tag = "game",
    description = "Authorization: public. Phase 0 returns 501. The success response is the target contract. Only published levels can be read without an owner or review token.",
    params(("id" = String, Path), ("locale" = Option<String>, Query)),
    responses((status = 200, description = "Target response", body = UserLevel), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn user_level(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/user-levels/{id}/status",
    tag = "game",
    description = "Authorization: review_token. Phase 0 returns 501. The success response is the target contract. The token grants status access only and is not a session.",
    params(("id" = String, Path), ("token" = String, Query)),
    security(("reviewToken" = [])),
    responses((status = 200, description = "Target response", body = UserLevelReview), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn user_level_status(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/user-levels",
    tag = "game",
    description = "Authorization: session. Phase 0 returns 501. The success response is the target contract.",
    params(("cursor" = Option<String>, Query)),
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = UserLevelList), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn my_user_levels(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/notifications/push/key",
    tag = "account",
    description = "Authorization: session. Phase 0 returns 501. The success response is the target contract.",
    security(("session" = [])),
    responses((status = 200, description = "Target response", body = PushKey), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn push_key(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/me/push-subscriptions",
    tag = "account",
    description = "Authorization: session. Phase 0 returns 501. The success response is the target contract.",
    request_body = PushSubscription,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 201, description = "Target response", body = PushRegistration), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn push_subscribe(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    delete, path = "/v1/me/push-subscriptions/{id}",
    tag = "account",
    description = "Authorization: owner. Phase 0 returns 501. The success response is the target contract.",
    params(("id" = String, Path), ("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 204, description = "Target response"), (status = 501, description = "Not implemented", body = Problem, content_type = "application/problem+json"), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn push_unsubscribe(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path = "/v1/reports",
    tag = "game",
    description = "Authorization: session. This route is implemented. Provider failures use authored hints or private review where applicable. Reports enter the audited moderation queue for profiles, rooms, messages, and player-made levels.",
    request_body = ReportCreate,
    params(("X-Cogore-CSRF" = String, Header, description = "Required value: 1. The Origin must match the site.")),
    security(("session" = [])),
    responses((status = 201, description = "Target response", body = Created), (status = 400, description = "Invalid request", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 403, description = "Access denied", body = Problem), (status = 429, description = "Rate limit", body = Problem))
)]
pub async fn report_create(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path="/v1/auth/email/link", tag="auth", description="Authorization: public. Batch2 target contract; unimplemented handlers return501.",
    request_body=EmailLink,
    params(("X-Cogore-CSRF"=String,Header,description="Required value: 1; Origin must match the site")),
    responses((status=200,description="Target response",body=AuthResult),(status=501,description="Not implemented",body=Problem),(status=400,description="Invalid request",body=Problem),(status=403,description="Access denied",body=Problem),(status=429,description="Rate limit",body=Problem))
)]
pub async fn email_link_post(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path="/v1/auth/email/link/preview", tag="auth", description="Authorization: public. Batch2 target contract; unimplemented handlers return501.",
    request_body=EmailLink,
    params(("X-Cogore-CSRF"=String,Header,description="Required value: 1; Origin must match the site")),
    responses((status=200,description="Target response",body=EmailLinkPreview),(status=501,description="Not implemented",body=Problem),(status=400,description="Invalid request",body=Problem),(status=403,description="Access denied",body=Problem),(status=429,description="Rate limit",body=Problem))
)]
pub async fn email_link_preview(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path="/v1/auth/recovery/finish/start", tag="auth", description="Authorization: recovery_token. Batch2 target contract; unimplemented handlers return501.",
    request_body=RecoveryFinishStart,
    params(("X-Cogore-CSRF"=String,Header,description="Required value: 1; Origin must match the site")),
    responses((status=202,description="Target response",body=Accepted),(status=501,description="Not implemented",body=Problem),(status=400,description="Invalid request",body=Problem),(status=403,description="Access denied",body=Problem),(status=429,description="Rate limit",body=Problem))
)]
pub async fn recovery_finish_start(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    post, path="/v1/me/recovery/cancel", tag="auth", description="Authorization: session. Batch2 target contract; unimplemented handlers return501.",
    params(("X-Cogore-CSRF"=String,Header,description="Required value: 1; Origin must match the site")),
    responses((status=204,description="Target response"),(status=501,description="Not implemented",body=Problem),(status=400,description="Invalid request",body=Problem),(status=403,description="Access denied",body=Problem),(status=429,description="Rate limit",body=Problem))
)]
pub async fn recovery_cancel_session(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(get,path="/robots.txt",tag="game",responses((status=200,description="API pages are not indexed",body=String,content_type="text/plain")))]
pub async fn robots() -> &'static str {
    "User-agent: *\nDisallow: /\n"
}

#[utoipa::path(get, path = "/s/{id}", tag = "public-pages", description = "Safe request-time HTML. Initial content contains only checked scalar results and the given board.",
    params(("id" = String, Path)),
    responses((status = 200, description = "Safe request-time HTML. Initial content contains only checked scalar results and the given board.", body = String, content_type = "text/html"), (status = 404, description = "Not found or unpublished locale", body = Problem), (status = 503, description = "Shell unavailable", body = Problem)))]
pub async fn share_page(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(get, path = "/embed/{id}", tag = "public-pages", description = "Safe request-time HTML. Initial content contains only checked scalar results and the given board.",
    params(("id" = String, Path)),
    responses((status = 200, description = "Safe request-time HTML. Initial content contains only checked scalar results and the given board.", body = String, content_type = "text/html"), (status = 404, description = "Not found or unpublished locale", body = Problem), (status = 503, description = "Shell unavailable", body = Problem)))]
pub async fn share_embed(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(get, path = "/{locale}/s/{id}", tag = "public-pages", description = "Safe request-time HTML. Initial content contains only checked scalar results and the given board.",
    params(("locale" = String, Path), ("id" = String, Path)),
    responses((status = 200, description = "Safe request-time HTML. Initial content contains only checked scalar results and the given board.", body = String, content_type = "text/html"), (status = 404, description = "Not found or unpublished locale", body = Problem), (status = 503, description = "Shell unavailable", body = Problem)))]
pub async fn share_locale_page(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(get, path = "/{locale}/embed/{id}", tag = "public-pages", description = "Safe request-time HTML. Initial content contains only checked scalar results and the given board.",
    params(("locale" = String, Path), ("id" = String, Path)),
    responses((status = 200, description = "Safe request-time HTML. Initial content contains only checked scalar results and the given board.", body = String, content_type = "text/html"), (status = 404, description = "Not found or unpublished locale", body = Problem), (status = 503, description = "Shell unavailable", body = Problem)))]
pub async fn share_locale_embed(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(get, path = "/d/{n}", tag = "public-pages", description = "Published daily redirect",
    params(("n" = u32, Path)),
    responses((status = 308, description = "Published daily redirect", body = String, content_type = "text/html"), (status = 404, description = "Not found or unpublished locale", body = Problem), (status = 503, description = "Shell unavailable", body = Problem)))]
pub async fn daily_short(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(get, path = "/{locale}/d/{n}", tag = "public-pages", description = "Published daily redirect",
    params(("locale" = String, Path), ("n" = u32, Path)),
    responses((status = 308, description = "Published daily redirect", body = String, content_type = "text/html"), (status = 404, description = "Not found or unpublished locale", body = Problem), (status = 503, description = "Shell unavailable", body = Problem)))]
pub async fn daily_locale_short(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(get, path = "/v1/shares/{id}/preview.svg", tag = "game", description = "Generated safe card SVG. Same checked input and layout as the PNG, with embedded glyph outlines. Optional image must exactly equal that immutable PNG URL; mismatch returns 404. The URL is comparison data only. No solution or player labels. Bounded render slots can return retryable 503.", params(("id" = String, Path), ("image" = Option<String>, Query, max_length = 2048)), responses((status = 200, description = "Safe outlined SVG", body = String, content_type = "image/svg+xml"), (status = 404, description = "Unavailable", body = Problem), (status = 503, description = "Render slots busy", body = Problem)))]
pub async fn share_preview_svg(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/daily", tag = "game",
    description = "Authorization: public. This read uses no-store. It does not include boards or full reports.",
    params(("cursor" = Option<String>, Query, description = "Strict positive decimal number below which to read up to31published days")),
    responses((status = 200, description = "Checked daily data", body = DailyArchive), (status = 400, description = "Invalid number or cursor", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 404, description = "Day unavailable", body = Problem), (status = 503, description = "Storage not ready", body = Problem))
)]
pub async fn daily_list(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/v1/me/daily/{n}", tag = "game",
    description = "Authorization: session. This read uses no-store. It does not include boards or full reports.",
    params(("n" = u32, Path)),
    security(("session" = [])),
    responses((status = 200, description = "Checked daily data", body = DailyPlayerResult), (status = 400, description = "Invalid number or cursor", body = Problem), (status = 401, description = "Sign in required", body = Problem), (status = 404, description = "Day unavailable", body = Problem), (status = 503, description = "Storage not ready", body = Problem))
)]
pub async fn daily_player_result(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/daily", tag = "public-pages",
    description = "Published Daily shell with escaped given-board metadata and approved locale text. No private solution data.",
    responses((status = 200, description = "Daily HTML", content_type = "text/html", body = String), (status = 404, description = "Day or locale unavailable", body = Problem), (status = 503, description = "Daily assets not ready", body = Problem))
)]
pub async fn daily_page(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/daily/{n}", tag = "public-pages",
    description = "Published Daily shell with escaped given-board metadata and approved locale text. No private solution data.",
    params(("n" = u32, Path)),
    responses((status = 200, description = "Daily HTML", content_type = "text/html", body = String), (status = 404, description = "Day or locale unavailable", body = Problem), (status = 503, description = "Daily assets not ready", body = Problem))
)]
pub async fn daily_number_page(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/{locale}/daily", tag = "public-pages",
    description = "Published Daily shell with escaped given-board metadata and approved locale text. No private solution data.",
    params(("locale" = String, Path)),
    responses((status = 200, description = "Daily HTML", content_type = "text/html", body = String), (status = 404, description = "Day or locale unavailable", body = Problem), (status = 503, description = "Daily assets not ready", body = Problem))
)]
pub async fn daily_locale_page(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/{locale}/daily/{n}", tag = "public-pages",
    description = "Published Daily shell with escaped given-board metadata and approved locale text. No private solution data.",
    params(("locale" = String, Path), ("n" = u32, Path)),
    responses((status = 200, description = "Daily HTML", content_type = "text/html", body = String), (status = 404, description = "Day or locale unavailable", body = Problem), (status = 503, description = "Daily assets not ready", body = Problem))
)]
pub async fn daily_locale_number_page(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/u/{handle}", tag = "public-pages",
    description = "Public profile. Private, deleted, banned and missing accounts return 404. Every response uses Cache-Control: no-store. Locale aliases are not published.",
    params(("handle" = String, Path)),
    responses((status = 200, description = "Current checked public profile", body = String, content_type = "text/html"), (status = 404, description = "Not public", body = Problem), (status = 503, description = "Temporarily unavailable", body = Problem))
)]
pub async fn public_profile_page_get(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    get, path = "/u/{handle}/preview.png", tag = "public-pages",
    description = "Public profile. Private, deleted, banned and missing accounts return 404. Every response uses Cache-Control: no-store. Locale aliases are not published.",
    params(("handle" = String, Path), ("theme" = Option<String>, Query, description = "oxblood or white-mask"), ("v" = Option<String>, Query, description = "Exact current public card hash; a mismatch returns 404")),
    responses((status = 200, description = "Current checked public profile", body = String, content_type = "image/png"), (status = 404, description = "Not public", body = Problem), (status = 503, description = "Temporarily unavailable", body = Problem))
)]
pub async fn public_profile_preview_get(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    head, path = "/u/{handle}", tag = "public-pages",
    description = "Public profile. Private, deleted, banned and missing accounts return 404. Every response uses Cache-Control: no-store. Locale aliases are not published.",
    params(("handle" = String, Path)),
    responses((status = 200, description = "Current checked public profile", body = String, content_type = "text/html"), (status = 404, description = "Not public", body = Problem), (status = 503, description = "Temporarily unavailable", body = Problem))
)]
pub async fn public_profile_page_head(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(
    head, path = "/u/{handle}/preview.png", tag = "public-pages",
    description = "Public profile. Private, deleted, banned and missing accounts return 404. Every response uses Cache-Control: no-store. Locale aliases are not published.",
    params(("handle" = String, Path), ("theme" = Option<String>, Query, description = "oxblood or white-mask"), ("v" = Option<String>, Query, description = "Exact current public card hash; a mismatch returns 404")),
    responses((status = 200, description = "Current checked public profile", body = String, content_type = "image/png"), (status = 404, description = "Not public", body = Problem), (status = 503, description = "Temporarily unavailable", body = Problem))
)]
pub async fn public_profile_preview_head(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(get, path="/v1/unsubscribe/{token}",tag="account",description="Sessionless, read-only confirmation. No account data. No-store, no-referrer, noindex. GET and HEAD do not change consent.",params(("token"=String,Path)),responses((status=200,description="Confirmation page",body=String,content_type="text/html"),(status=400,description="Invalid token",body=Problem),(status=503,description="Verifier unavailable",body=Problem)))]
pub async fn unsubscribe_get(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(head, path="/v1/unsubscribe/{token}",tag="account",description="Sessionless, read-only confirmation. No account data. No-store, no-referrer, noindex. GET and HEAD do not change consent.",params(("token"=String,Path)),responses((status=200,description="Confirmation page",body=String,content_type="text/html"),(status=400,description="Invalid token",body=Problem),(status=503,description="Verifier unavailable",body=Problem)))]
pub async fn unsubscribe_head(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(post,path="/v1/unsubscribe/{token}",tag="account",description="Sessionless signed token. No cookie, CSRF or Origin is required. Empty body or exact List-Unsubscribe=One-Click form only, at most64 bytes. Valid but expired, missing, used or old-generation records have the same204 result. No-store and no-referrer.",params(("token"=String,Path)),responses((status=204,description="Request handled without identity disclosure"),(status=400,description="Invalid token or body",body=Problem),(status=413,description="Body too large",body=Problem),(status=429,description="Rate limit",body=Problem),(status=503,description="Verifier unavailable",body=Problem)))]
pub async fn unsubscribe_post(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}
#[utoipa::path(get,path="/v1/me/notice-settings",tag="account",description="Current private notice purposes, consent and exact generations. Session required; private, no-store. Idle pause remains false until RET-05b is implemented.",security(("session"=[])),responses((status=200,description="Current states",body=NoticeSettings),(status=401,description="Sign in required",body=Problem),(status=503,description="Unavailable",body=Problem)))]
pub async fn notice_settings(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}
#[utoipa::path(post,path="/v1/me/notices/{purpose}/enable",tag="account",description="Explicit enable action. Account lock and live session check. Only an exact canonical generation can enable the selected purpose. A conflict requires a fresh read and a new user action.",params(("purpose"=NoticePurpose,Path),("X-Cogore-CSRF"=String,Header,description="Required value1 and matching site Origin")),request_body=EnableNotice,security(("session"=[])),responses((status=200,description="New state",body=NoticeState),(status=400,description="Invalid generation or unverified email",body=Problem),(status=401,description="Sign in required",body=Problem),(status=403,description="CSRF rejected",body=Problem),(status=404,description="Unknown notice purpose",body=Problem),(status=409,description="notice.stale_generation; no change",body=Problem),(status=429,description="Rate limit",body=Problem),(status=503,description="Unavailable or exhausted generation",body=Problem)))]
pub async fn notice_enable(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(get,path="/v1/me/notices",tag="account",description="Private current inbox. At most20 raw items per page from the newest100 display rows within90 days. Current privacy checks can make a page short or empty while nextCursor remains present. pending means that an omitted item needs a bounded current-result refresh. Owner-bound canonical cursor; unknown query fields are rejected. Full live session recheck; no-store.",params(("cursor"=Option<String>,Query,description="Canonical owner-bound page cursor")),security(("session"=[])),responses((status=200,description="Checked inbox page",body=NoticePage),(status=400,description="Invalid query or cursor",body=Problem),(status=401,description="Sign in required",body=Problem),(status=503,description="Unavailable",body=Problem)))]
pub async fn notices(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}

#[utoipa::path(post,path="/v1/me/notices/{id}/read",tag="account",description="Mark one current visible own notice read. Empty body and no query fields. Full session recheck after account locks, CSRF and30 attempts per minute. A pending reference commits only its refresh request and leaves readAt unchanged. Repeated resolved own reads are idempotent. No-store.",params(("id"=String,Path,description="Canonical notice UUID"),("X-Cogore-CSRF"=String,Header,description="Required value1 and matching site Origin")),security(("session"=[])),responses((status=204,description="Notice read"),(status=400,description="Invalid ID, body or query",body=Problem),(status=401,description="Sign in required",body=Problem),(status=403,description="CSRF rejected",body=Problem),(status=404,description="No current visible own notice",body=Problem),(status=409,description="notice.pending; readAt is unchanged",body=Problem),(status=429,description="Rate limit",body=Problem),(status=503,description="Unavailable",body=Problem)))]
pub async fn notice_read(Extension(id): Extension<RequestId>) -> Response {
    problem_response(ApiError::NotImplemented, &id.0)
}
