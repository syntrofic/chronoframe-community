use crate::{
    api::{ApiError, App, Result},
    auth, store,
};
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{Sqlite, SqlitePool, Transaction};
use std::sync::Arc;

pub const INVALID_PROFILE: ApiError = ApiError(StatusCode::UNPROCESSABLE_ENTITY, "invalid_profile");
pub const INITIALIZATION_REQUIRED: ApiError =
    ApiError(StatusCode::FORBIDDEN, "initialization_required");
const INITIALIZATION_COMPLETED: ApiError =
    ApiError(StatusCode::CONFLICT, "initialization_completed");
const USERNAME_CONFLICT: ApiError = ApiError(StatusCode::CONFLICT, "username_unavailable");
const INVALID_USERNAME: ApiError = ApiError(StatusCode::UNPROCESSABLE_ENTITY, "invalid_username");
const PROFILE_MISSING: ApiError = ApiError(StatusCode::NOT_FOUND, "gallery_not_found");

fn default_home_view() -> String {
    "photos".into()
}

fn default_theme() -> String {
    "system".into()
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileDraft {
    pub display_name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub slogan: String,
    #[serde(default = "default_home_view")]
    pub home_view: String,
    #[serde(default = "default_theme")]
    pub theme: String,
}

impl ProfileDraft {
    pub fn fallback(username: &str) -> Self {
        Self {
            display_name: username.into(),
            author: String::new(),
            slogan: String::new(),
            home_view: default_home_view(),
            theme: default_theme(),
        }
    }

    pub fn normalize(mut self) -> Option<Self> {
        self.display_name = self.display_name.trim().to_owned();
        self.author = self.author.trim().to_owned();
        self.slogan = self.slogan.trim().to_owned();
        let text_ok = |value: &str, limit: usize| {
            value.chars().count() <= limit && !value.chars().any(char::is_control)
        };
        if self.display_name.is_empty()
            || !text_ok(&self.display_name, 60)
            || !text_ok(&self.author, 80)
            || !text_ok(&self.slogan, 160)
            || !matches!(self.home_view.as_str(), "photos" | "albums")
            || !matches!(self.theme.as_str(), "light" | "dark" | "system")
        {
            return None;
        }
        Some(self)
    }
}

#[derive(sqlx::FromRow)]
struct Projection {
    current: Option<String>,
    review_state: Option<String>,
    reason: Option<String>,
    published: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProfileVersionView {
    published: Option<ProfileDraft>,
    #[serde(skip_serializing_if = "Option::is_none")]
    draft: Option<ProfileDraft>,
    review_state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

fn decode(value: Option<String>) -> anyhow::Result<Option<ProfileDraft>> {
    Ok(value.as_deref().map(serde_json::from_str).transpose()?)
}

async fn projection(db: &SqlitePool, owner: &str) -> Result<Option<Projection>> {
    Ok(sqlx::query_as(
        "SELECT latest.body AS current, latest.state AS review_state, latest.reason,
                approved.body AS published
         FROM account_names n
         LEFT JOIN profile_revisions latest ON latest.seq=(
           SELECT max(seq) FROM profile_revisions WHERE owner=n.owner
         )
         LEFT JOIN profile_revisions approved ON approved.seq=(
           SELECT max(seq) FROM profile_revisions WHERE owner=n.owner AND state='approved'
         )
         WHERE n.owner=?",
    )
    .bind(owner)
    .fetch_optional(db)
    .await?)
}

fn owner_view(projection: Option<Projection>) -> Result<ProfileVersionView> {
    let projection = projection.unwrap_or(Projection {
        current: None,
        review_state: None,
        reason: None,
        published: None,
    });
    Ok(ProfileVersionView {
        published: decode(projection.published).map_err(ApiError::internal)?,
        draft: decode(projection.current).map_err(ApiError::internal)?,
        review_state: projection.review_state.unwrap_or_else(|| "approved".into()),
        reason: projection.reason,
    })
}

pub async fn is_initialized(db: &SqlitePool, owner: &str) -> Result<bool> {
    Ok(sqlx::query_scalar::<_, Option<i64>>(
        "SELECT initialized_at FROM account_profiles WHERE owner=?",
    )
    .bind(owner)
    .fetch_optional(db)
    .await?
    .flatten()
    .is_some())
}

pub async fn require_initialized(db: &SqlitePool, owner: &str) -> Result<()> {
    if is_initialized(db, owner).await? {
        Ok(())
    } else {
        Err(INITIALIZATION_REQUIRED)
    }
}

pub async fn public_profile(
    db: &SqlitePool,
    owner: &str,
    username: &str,
) -> Result<Option<ProfileDraft>> {
    if !is_initialized(db, owner).await? {
        return Ok(None);
    }
    let published: Option<String> = sqlx::query_scalar(
        "SELECT body FROM profile_revisions WHERE owner=? AND state='approved' ORDER BY seq DESC LIMIT 1",
    )
    .bind(owner)
    .fetch_optional(db)
    .await?;
    let published = decode(published).map_err(ApiError::internal)?;
    Ok(Some(
        published.unwrap_or_else(|| ProfileDraft::fallback(username)),
    ))
}

pub async fn replace(
    tx: &mut Transaction<'_, Sqlite>,
    owner: &str,
    draft: &ProfileDraft,
    text_changed: bool,
) -> anyhow::Result<String> {
    let body = serde_json::to_string(draft)?;
    let active: Option<(String, String, String)> = sqlx::query_as(
        "SELECT id,body,state FROM profile_revisions WHERE owner=? ORDER BY seq DESC LIMIT 1",
    )
    .bind(owner)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some((id, existing, state)) = active
        && existing == body
        && matches!(state.as_str(), "approved" | "pending")
    {
        return Ok(id);
    }
    sqlx::query(
        "DELETE FROM moderation_jobs WHERE kind='edit' AND target_id IN
         (SELECT id FROM profile_revisions WHERE owner=? AND state='pending')",
    )
    .bind(owner)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE profile_revisions SET state='superseded' WHERE owner=? AND state='pending'",
    )
    .bind(owner)
    .execute(&mut **tx)
    .await?;
    let revision = store::uuid();
    let state = if text_changed { "pending" } else { "approved" };
    sqlx::query("INSERT INTO profile_revisions(id,owner,body,state) VALUES (?,?,?,?)")
        .bind(&revision)
        .bind(owner)
        .bind(body)
        .bind(state)
        .execute(&mut **tx)
        .await?;
    Ok(revision)
}

fn version_json(view: &ProfileVersionView) -> Value {
    json!({
        "published": view.published,
        "draft": view.draft,
        "reviewState": view.review_state,
        "reason": view.reason,
    })
}

async fn owner_response(app: &App, owner: &str) -> Result<Json<Value>> {
    let username = store::account_name(&app.db, owner)
        .await?
        .ok_or(PROFILE_MISSING)?;
    let initialized = is_initialized(&app.db, owner).await?;
    let versions = owner_view(projection(&app.db, owner).await?)?;
    let effective = versions
        .draft
        .clone()
        .or(versions.published.clone())
        .unwrap_or_else(|| ProfileDraft::fallback(&username));
    Ok(Json(json!({
        "username": username,
        "initialized": initialized,
        "profile": effective,
        "versions": version_json(&versions),
    })))
}

pub async fn read(State(app): State<Arc<App>>, headers: HeaderMap) -> Result<Json<Value>> {
    let owner = auth::owner(&app, &headers, false).await?;
    owner_response(&app, &owner).await
}

pub async fn update(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Json(input): Json<ProfileDraft>,
) -> Result<(StatusCode, Json<Value>)> {
    let owner = auth::owner(&app, &headers, true).await?;
    require_initialized(&app.db, &owner).await?;
    let draft = input.normalize().ok_or(INVALID_PROFILE)?;
    let username = store::account_name(&app.db, &owner)
        .await?
        .ok_or(PROFILE_MISSING)?;
    let published_body: Option<String> = sqlx::query_scalar(
        "SELECT body FROM profile_revisions WHERE owner=? AND state='approved' ORDER BY seq DESC LIMIT 1",
    )
    .bind(&owner)
    .fetch_optional(&app.db)
    .await?;
    let published = decode(published_body).map_err(ApiError::internal)?;
    let baseline = published.unwrap_or_else(|| ProfileDraft::fallback(&username));
    let text_changed = draft.display_name != baseline.display_name
        || draft.author != baseline.author
        || draft.slogan != baseline.slogan;
    let mut tx = app.db.begin_with("BEGIN IMMEDIATE").await?;
    let revision = replace(&mut tx, &owner, &draft, text_changed)
        .await
        .map_err(ApiError::internal)?;
    tx.commit().await?;
    crate::moderation::EDIT_WAKE.notify_one();
    Ok((StatusCode::ACCEPTED, Json(json!({"revisionId": revision}))))
}

pub async fn public(
    State(app): State<Arc<App>>,
    axum::extract::Path(user): axum::extract::Path<String>,
) -> Result<Json<Value>> {
    let username = store::canonical_username(&user).ok_or(PROFILE_MISSING)?;
    let owner = store::account_id(&app.db, &username)
        .await?
        .ok_or(PROFILE_MISSING)?;
    let profile = public_profile(&app.db, &owner, &username)
        .await?
        .ok_or(PROFILE_MISSING)?;
    Ok(Json(json!({"username": username, "profile": profile})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Initialization {
    pub username: String,
    pub display_name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub slogan: String,
    #[serde(default = "default_home_view")]
    pub home_view: String,
    #[serde(default = "default_theme")]
    pub theme: String,
}

pub async fn read_initialization(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
) -> Result<Json<Value>> {
    let owner = auth::owner(&app, &headers, false).await?;
    owner_response(&app, &owner).await
}

pub async fn initialize(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Json(input): Json<Initialization>,
) -> Result<(StatusCode, Json<Value>)> {
    let owner = auth::owner(&app, &headers, true).await?;
    if is_initialized(&app.db, &owner).await? {
        return Err(INITIALIZATION_COMPLETED);
    }
    let username = store::canonical_username(&input.username).ok_or(INVALID_USERNAME)?;
    let draft = ProfileDraft {
        display_name: input.display_name,
        author: input.author,
        slogan: input.slogan,
        home_view: input.home_view,
        theme: input.theme,
    }
    .normalize()
    .ok_or(INVALID_PROFILE)?;

    let mut tx = app.db.begin_with("BEGIN IMMEDIATE").await?;
    let current = store::account_name(&app.db, &owner)
        .await?
        .ok_or(PROFILE_MISSING)?;
    if username != current {
        let claimed_by: Option<String> =
            sqlx::query_scalar("SELECT owner FROM account_names WHERE username=?")
                .bind(&username)
                .fetch_optional(&mut *tx)
                .await?;
        if claimed_by
            .as_deref()
            .is_some_and(|claimed| claimed != owner)
        {
            return Err(USERNAME_CONFLICT);
        }
        sqlx::query("UPDATE account_names SET username=? WHERE owner=?")
            .bind(&username)
            .bind(&owner)
            .execute(&mut *tx)
            .await?;
    }
    let revision = replace(&mut tx, &owner, &draft, true)
        .await
        .map_err(ApiError::internal)?;
    sqlx::query(
        "INSERT INTO account_profiles(owner,initialized_at) VALUES (?,unixepoch())
         ON CONFLICT(owner) DO UPDATE SET initialized_at=coalesce(account_profiles.initialized_at,excluded.initialized_at)",
    )
    .bind(&owner)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    crate::moderation::EDIT_WAKE.notify_one();
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({"username": username, "initialized": true, "revisionId": revision})),
    ))
}

#[derive(sqlx::FromRow)]
struct ProfileClaimRow {
    id: String,
    owner: String,
    body: String,
    lease: String,
    expires_at: i64,
}

pub async fn claim_profile(
    db: &SqlitePool,
    automatic: bool,
    automatic_enabled: bool,
) -> Result<Option<crate::catalog::EditClaim>> {
    let row: Option<ProfileClaimRow> = sqlx::query_as(
        "UPDATE profile_revisions SET review_lease=?,review_until=unixepoch()+?
         WHERE seq=(SELECT e.seq FROM profile_revisions e LEFT JOIN moderation_jobs m
           ON m.kind='edit' AND m.target_id=e.id
           WHERE e.state='pending' AND (e.review_until IS NULL OR e.review_until<=unixepoch())
           AND CASE WHEN ? THEN coalesce(m.blocked,0)=0 ELSE NOT ? OR m.remote_id IS NULL END
           ORDER BY e.seq LIMIT 1)
         RETURNING id,owner,body,review_lease AS lease,review_until AS expires_at",
    )
    .bind(store::uuid())
    .bind(store::REVIEW_SECONDS)
    .bind(automatic)
    .bind(automatic_enabled)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|row| crate::catalog::EditClaim {
        id: row.id,
        target_type: "profile".into(),
        target_id: row.owner,
        body: row.body,
        lease: row.lease,
        expires_at: row.expires_at,
    }))
}

pub async fn complete_profile(
    db: &SqlitePool,
    id: &str,
    lease: &str,
    result: &crate::api::ReviewResult,
) -> Result<StatusCode> {
    result.validate()?;
    let state = result.decision.state();
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let changed = sqlx::query(
        "UPDATE profile_revisions SET state=?,reason=? WHERE id=? AND review_lease=? AND state='pending' AND review_until>unixepoch()",
    )
    .bind(state)
    .bind(&result.reason)
    .bind(id)
    .bind(lease)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if changed > 0 {
        sqlx::query("DELETE FROM moderation_jobs WHERE kind='edit' AND target_id=?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(StatusCode::NO_CONTENT);
    }
    let replay: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM profile_revisions WHERE id=? AND review_lease=? AND state=? AND reason IS ?)",
    )
    .bind(id)
    .bind(lease)
    .bind(state)
    .bind(&result.reason)
    .fetch_one(&mut *tx)
    .await?;
    if replay {
        tx.commit().await?;
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError(StatusCode::CONFLICT, "review_lease_inactive"))
    }
}

pub async fn claim(State(app): State<Arc<App>>, headers: HeaderMap) -> Result<Response> {
    crate::api::reviewer(&app, &headers)?;
    let Some(task) = claim_profile(&app.db, false, app.moderation_enabled).await? else {
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    let content: Value = serde_json::from_str(&task.body).map_err(ApiError::internal)?;
    Ok(Json(json!({
        "id":task.id,
        "type":"profile",
        "target_id":task.target_id,
        "content":content,
        "lease":task.lease,
        "expires_at":task.expires_at,
    }))
    .into_response())
}

pub async fn review(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Path((id, lease)): Path<(String, String)>,
    Json(result): Json<crate::api::ReviewResult>,
) -> Result<StatusCode> {
    crate::api::reviewer(&app, &headers)?;
    complete_profile(&app.db, &id, &lease, &result).await
}
