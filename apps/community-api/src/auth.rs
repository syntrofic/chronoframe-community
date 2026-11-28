use crate::{
    api::{ApiError, App, Result, UNAUTHORIZED},
    profile, store,
};
use anyhow::{Context, ensure};
use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use openidconnect::{
    AuthorizationCode, ClientId, ClientSecret, CsrfToken, IssuerUrl, Nonce, OAuth2TokenResponse,
    PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope, TokenResponse,
    core::{CoreAuthenticationFlow, CoreClient, CoreProviderMetadata},
};
use reqwest::{Client, Url};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{env, sync::Arc, time::Duration};

const SESSION_COOKIE: &str = "__Host-chronoframe-session";
const LOGIN_COOKIE: &str = "__Host-chronoframe-login";
const SESSION_SECONDS: i64 = 7 * 24 * 3600;
const AUTH_UNAVAILABLE: ApiError =
    ApiError(StatusCode::SERVICE_UNAVAILABLE, "casdoor_not_configured");

pub struct Casdoor {
    issuer: IssuerUrl,
    origin: String,
    callback: RedirectUrl,
    client_id: ClientId,
    secret: ClientSecret,
    http: Client,
}

impl Casdoor {
    pub fn load() -> anyhow::Result<Option<Self>> {
        let Some(client_id) = env::var("CASDOOR_CLIENT_ID")
            .ok()
            .filter(|value| !value.is_empty())
        else {
            return Ok(None);
        };
        let issuer_setting = env::var("CASDOOR_ISSUER").context("Set CASDOOR_ISSUER")?;
        let issuer = Url::parse(&issuer_setting)?;
        let origin = Url::parse(
            &env::var("CHRONOFRAME_PUBLIC_ORIGIN").context("Set CHRONOFRAME_PUBLIC_ORIGIN")?,
        )?;
        for url in [&issuer, &origin] {
            ensure!(
                url.scheme() == "https"
                    && url.host().is_some()
                    && url.username().is_empty()
                    && url.password().is_none()
                    && url.query().is_none()
                    && url.fragment().is_none(),
                "Casdoor and the site must use HTTPS URLs"
            );
        }
        ensure!(
            origin.path() == "/",
            "CHRONOFRAME_PUBLIC_ORIGIN must be an origin"
        );
        let secret = env::var("CASDOOR_CLIENT_SECRET").context("Set CASDOOR_CLIENT_SECRET")?;
        ensure!(!secret.is_empty(), "CASDOOR_CLIENT_SECRET is empty");
        Ok(Some(Self {
            issuer: IssuerUrl::new(issuer_setting)?,
            callback: RedirectUrl::from_url(origin.join("api/auth/callback")?),
            origin: origin.origin().ascii_serialization(),
            client_id: ClientId::new(client_id),
            secret: ClientSecret::new(secret),
            http: Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(12))
                .build()?,
        }))
    }

    async fn discover(&self) -> Result<CoreProviderMetadata> {
        CoreProviderMetadata::discover_async(self.issuer.clone(), &self.http)
            .await
            .map_err(|error| {
                tracing::warn!(%error, "Casdoor discovery failed");
                ApiError(StatusCode::BAD_GATEWAY, "casdoor_unavailable")
            })
    }
}

fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|item| item.trim().split_once('='))
        .find(|(key, value)| *key == name && value.len() <= 512 && !value.is_empty())
        .map(|(_, value)| value)
}

fn set_cookie(response: &mut Response, name: &str, value: &str, seconds: i64) {
    let value =
        format!("{name}={value}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={seconds}");
    response.headers_mut().append(
        header::SET_COOKIE,
        value.parse().expect("safe generated cookie"),
    );
}

fn request_token<'a>(app: &App, headers: &'a HeaderMap, write: bool) -> Result<(&'a str, bool)> {
    if app.allow_dev_sessions
        && let Ok(token) = crate::api::bearer(headers)
    {
        return Ok((token, true));
    }
    let token = cookie(headers, SESSION_COOKIE).ok_or(UNAUTHORIZED)?;
    if write
        && !app.casdoor.as_ref().is_some_and(|casdoor| {
            headers
                .get(header::ORIGIN)
                .is_some_and(|origin| origin == casdoor.origin.as_str())
        })
    {
        return Err(ApiError(StatusCode::FORBIDDEN, "invalid_origin"));
    }
    Ok((token, false))
}

pub async fn owner(app: &App, headers: &HeaderMap, write: bool) -> Result<String> {
    let (token, dev) = request_token(app, headers, write)?;
    sqlx::query_scalar(
        "SELECT s.owner FROM sessions s JOIN accounts a ON a.id=s.owner
         WHERE s.digest=? AND s.expires_at>unixepoch() AND (a.issuer='local-dev')=?",
    )
    .bind(store::digest(token.as_bytes()))
    .bind(dev)
    .fetch_optional(&app.db)
    .await?
    .ok_or(UNAUTHORIZED)
}

pub async fn session(State(app): State<Arc<App>>, headers: HeaderMap) -> Result<Json<Value>> {
    let id = match owner(&app, &headers, false).await {
        Ok(owner) => Some(owner),
        Err(error) if error.0 == StatusCode::UNAUTHORIZED => None,
        Err(error) => return Err(error),
    };
    let username = match &id {
        Some(owner) => store::account_name(&app.db, owner).await?,
        None => None,
    };
    let initialized = match &id {
        Some(owner) => profile::is_initialized(&app.db, owner).await?,
        None => false,
    };
    Ok(Json(
        json!({"id":id,"username":username,"initialized":initialized,"casdoor_available":app.casdoor.is_some(),"dev_sessions":app.allow_dev_sessions}),
    ))
}

fn login_failed() -> Response {
    Redirect::to("/?login=failed").into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum LoginProvider {
    GitHub,
    Google,
}

#[derive(Deserialize)]
pub struct LoginQuery {
    provider: Option<LoginProvider>,
}

pub async fn login(
    State(app): State<Arc<App>>,
    Query(query): Query<LoginQuery>,
) -> Result<Response> {
    let casdoor = app.casdoor.as_ref().ok_or(AUTH_UNAVAILABLE)?;
    let Ok(provider) = casdoor.discover().await else {
        return Ok(login_failed());
    };
    let client = CoreClient::from_provider_metadata(
        provider,
        casdoor.client_id.clone(),
        Some(casdoor.secret.clone()),
    )
    .set_redirect_uri(casdoor.callback.clone());
    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let mut request = client
        .authorize_url(
            CoreAuthenticationFlow::AuthorizationCode,
            CsrfToken::new_random,
            Nonce::new_random,
        )
        .add_scope(Scope::new("profile".into()))
        .set_pkce_challenge(challenge);
    if let Some(provider) = query.provider {
        let hint = match provider {
            LoginProvider::GitHub => "github",
            LoginProvider::Google => "google",
        };
        request = request.add_extra_param("provider_hint", hint);
    }
    let (url, state, nonce) = request.url();
    let browser = store::uuid();
    let mut tx = app.db.begin().await?;
    sqlx::query("DELETE FROM auth_flows WHERE expires_at<=unixepoch()")
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO auth_flows(digest,browser,nonce,verifier,expires_at) VALUES (?,?,?,?,unixepoch()+600)")
        .bind(store::digest(state.secret().as_bytes())).bind(store::digest(browser.as_bytes()))
        .bind(nonce.secret()).bind(verifier.secret()).execute(&mut *tx).await?;
    tx.commit().await?;
    let mut response = Redirect::to(url.as_str()).into_response();
    set_cookie(&mut response, LOGIN_COOKIE, &browser, 600);
    Ok(response)
}

#[derive(Deserialize)]
pub struct Callback {
    code: Option<String>,
    state: Option<String>,
}

pub async fn callback(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(query): Query<Callback>,
) -> Result<Response> {
    let casdoor = app.casdoor.as_ref().ok_or(AUTH_UNAVAILABLE)?;
    let (Some(code), Some(state), Some(browser)) =
        (query.code, query.state, cookie(&headers, LOGIN_COOKIE))
    else {
        return Ok(login_failed());
    };
    let flow: Option<(String, String)> = sqlx::query_as(
        "DELETE FROM auth_flows WHERE digest=? AND browser=? AND expires_at>unixepoch() RETURNING nonce,verifier"
    ).bind(store::digest(state.as_bytes())).bind(store::digest(browser.as_bytes()))
        .fetch_optional(&app.db).await?;
    let Some((nonce, verifier)) = flow else {
        return Ok(login_failed());
    };
    let Ok(provider) = casdoor.discover().await else {
        return Ok(login_failed());
    };
    let client = CoreClient::from_provider_metadata(
        provider,
        casdoor.client_id.clone(),
        Some(casdoor.secret.clone()),
    )
    .set_redirect_uri(casdoor.callback.clone());
    let exchange = client
        .exchange_code(AuthorizationCode::new(code))
        .map_err(|_| ApiError(StatusCode::BAD_GATEWAY, "casdoor_unavailable"))?;
    let response = exchange
        .set_pkce_verifier(PkceCodeVerifier::new(verifier))
        .request_async(&casdoor.http)
        .await;
    let Ok(response) = response else {
        tracing::warn!("Casdoor token exchange failed");
        return Ok(login_failed());
    };
    let Some(id_token) = response.id_token() else {
        return Ok(login_failed());
    };
    let nonce = Nonce::new(nonce);
    let verifier = client.id_token_verifier();
    let Ok(claims) = id_token.claims(&verifier, &nonce) else {
        tracing::warn!("Casdoor ID token failed verification");
        return Ok(login_failed());
    };
    let mut preferred = claims
        .preferred_username()
        .map(|name| name.as_str().to_owned());
    if preferred.is_none()
        && let Ok(request) = client.user_info(
            response.access_token().clone(),
            Some(claims.subject().clone()),
        )
        && let Ok(info) = request
            .request_async::<openidconnect::EmptyAdditionalClaims, _, openidconnect::core::CoreGenderClaim>(&casdoor.http)
            .await
    {
        preferred = info
            .preferred_username()
            .map(|name| name.as_str().to_owned());
    }
    let (token, username) = store::issue_session(
        &app.db,
        claims.issuer().as_str(),
        claims.subject().as_str(),
        preferred.as_deref(),
        SESSION_SECONDS,
    )
    .await
    .map_err(ApiError::internal)?;
    let owner = store::account_id(&app.db, &username)
        .await?
        .ok_or(UNAUTHORIZED)?;
    let target = if profile::is_initialized(&app.db, &owner).await? {
        format!("/{username}/")
    } else {
        "/onboarding".into()
    };
    let mut redirect = Redirect::to(&target).into_response();
    set_cookie(&mut redirect, LOGIN_COOKIE, "", 0);
    set_cookie(&mut redirect, SESSION_COOKIE, &token, SESSION_SECONDS);
    Ok(redirect)
}

pub async fn logout(State(app): State<Arc<App>>, headers: HeaderMap) -> Result<Response> {
    let (token, _) = request_token(&app, &headers, true)?;
    sqlx::query("DELETE FROM sessions WHERE digest=?")
        .bind(store::digest(token.as_bytes()))
        .execute(&app.db)
        .await?;
    let mut result = StatusCode::NO_CONTENT.into_response();
    set_cookie(&mut result, SESSION_COOKIE, "", 0);
    Ok(result)
}
