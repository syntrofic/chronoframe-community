use crate::{
    auth, catalog,
    images::ImageService,
    profile,
    store::{self, MAX_INPUT_BYTES, PHOTO_LIMIT, Photo, RESERVED, REVIEW_SECONDS, Reserve},
};
use axum::{
    Json, Router,
    body::{Body, to_bytes},
    extract::{DefaultBodyLimit, OriginalUri, Path, Query, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use std::{sync::Arc, time::Duration};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;

pub struct App {
    pub db: SqlitePool,
    pub images: Arc<ImageService>,
    pub allow_dev_sessions: bool,
    pub review_digest: Option<String>,
    pub moderation_enabled: bool,
    pub moderator: Option<Arc<crate::moderation::Moderator>>,
    pub casdoor: Option<auth::Casdoor>,
    pub upload_slots: Semaphore,
    pub read_slots: Arc<Semaphore>,
}

pub fn router(app: Arc<App>) -> Router {
    let account = Router::new()
        .route("/quota", get(quota))
        .route("/tours", get(crate::tours::list).put(crate::tours::update))
        .route("/photos", get(photos))
        .route("/profile", get(profile::read).put(profile::update))
        .route(
            "/profile/avatar",
            post(profile::upload_avatar)
                .route_layer(DefaultBodyLimit::max(5 * 1024 * 1024 + 64 * 1024))
                .delete(profile::delete_avatar),
        )
        .route("/library", get(catalog::library))
        .route("/library/version", get(catalog::library_version))
        .route("/library/recent", get(catalog::recent))
        .route("/photos/{id}", put(catalog::edit_photo))
        .route("/albums", get(catalog::albums).post(catalog::create_album))
        .route(
            "/albums/{id}",
            put(catalog::edit_album).delete(catalog::delete_album),
        )
        .route("/albums/{id}/photos", post(catalog::add_album_photos))
        .route("/photos/{id}/content", get(photo_content))
        .route("/uploads", get(uploads).post(upload))
        .route("/uploads/{id}", get(upload_status).delete(delete_upload));
    let gallery = account
        .clone()
        .route("/health", get(|| async { StatusCode::NO_CONTENT }))
        .route("/auth/login", get(auth::login))
        .route("/auth/callback", get(auth::callback))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/session", get(auth::session))
        .route(
            "/onboarding",
            get(profile::read_initialization).post(profile::initialize),
        )
        .route("/legacy/{owner}", get(catalog::legacy_name))
        .route("/u/{user}/albums", get(catalog::user_albums))
        .route("/u/{user}/albums/{album}", get(catalog::album))
        .route(
            "/u/{user}/albums/{album}/photos/{photo}",
            get(catalog::album_image),
        );
    let account = account
        .route_layer(middleware::from_fn_with_state(
            app.clone(),
            require_route_owner,
        ))
        .route("/gallery", get(catalog::gallery))
        .route("/gallery/profile", get(profile::public))
        .route("/gallery/avatar", get(profile::public_avatar))
        .route("/gallery/albums/{album}", get(catalog::album))
        .route(
            "/gallery/albums/resolve/{segment}",
            get(catalog::resolve_album),
        )
        .route("/gallery/photos/{photo}", get(catalog::gallery_image));
    let review = Router::new()
        .route("/claims", post(review_claim))
        .route("/claims/{id}/{lease}/content", get(review_content))
        .route("/claims/{id}/{lease}/result", post(review_result))
        .route("/edits/claims", post(catalog::claim))
        .route("/edits/claims/{id}/{lease}/result", post(catalog::review))
        .route("/profiles/claims", post(profile::claim))
        .route(
            "/profiles/claims/{id}/{lease}/result",
            post(profile::review),
        );
    Router::new()
        .nest("/api", gallery.clone())
        .nest("/community-api", gallery)
        .nest("/{user}/api", account)
        .nest("/internal/review", review)
        .with_state(app)
}

#[derive(Deserialize)]
struct AccountPath {
    user: String,
}

#[derive(Deserialize)]
pub struct ResourceId {
    pub id: String,
}

async fn require_route_owner(
    State(app): State<Arc<App>>,
    Path(AccountPath { user }): Path<AccountPath>,
    request: Request,
    next: Next,
) -> Result<Response> {
    let owner = auth::owner(&app, request.headers(), false).await?;
    const MISSING_GALLERY: ApiError = ApiError(StatusCode::NOT_FOUND, "gallery_not_found");
    let username = store::canonical_username(&user).ok_or(MISSING_GALLERY)?;
    if store::account_name(&app.db, &owner).await?.as_deref() != Some(username.as_str()) {
        return Err(MISSING_GALLERY);
    }
    profile::require_initialized(&app.db, &owner).await?;
    Ok(next.run(request).await)
}

#[derive(Debug)]
pub struct ApiError(pub StatusCode, pub &'static str);

impl ApiError {
    pub fn internal(error: impl std::fmt::Display) -> Self {
        tracing::error!(%error, "Gallery request failed");
        Self(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error":self.1}))).into_response()
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        tracing::error!(%error, "Gallery database error");
        Self(StatusCode::INTERNAL_SERVER_ERROR, "database_error")
    }
}

pub type Result<T> = std::result::Result<T, ApiError>;

pub const UNAUTHORIZED: ApiError = ApiError(StatusCode::UNAUTHORIZED, "authentication_required");
pub const MISSING: ApiError = ApiError(StatusCode::NOT_FOUND, "photo_not_found");
const BUSY: ApiError = ApiError(StatusCode::SERVICE_UNAVAILABLE, "gallery_busy");

pub fn bearer(headers: &HeaderMap) -> Result<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split_once(' '))
        .filter(|(scheme, token)| {
            scheme.eq_ignore_ascii_case("bearer") && !token.is_empty() && token.len() <= 512
        })
        .map(|(_, token)| token)
        .ok_or(UNAUTHORIZED)
}

async fn quota(State(app): State<Arc<App>>, headers: HeaderMap) -> Result<Json<Value>> {
    let owner = auth::owner(&app, &headers, false).await?;
    let used: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM uploads WHERE owner=? AND {RESERVED}"
    ))
    .bind(owner)
    .fetch_one(&app.db)
    .await?;
    Ok(Json(json!({"used":used,"limit":PHOTO_LIMIT})))
}

#[derive(Deserialize)]
struct UploadName {
    name: String,
}

async fn upload(
    State(app): State<Arc<App>>,
    Query(input): Query<UploadName>,
    OriginalUri(uri): OriginalUri,
    request: Request,
) -> Result<(StatusCode, Json<Value>)> {
    let owner = auth::owner(&app, request.headers(), true).await?;
    let key = request
        .headers()
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .filter(|key| store::valid_uuid(key))
        .ok_or(ApiError(StatusCode::BAD_REQUEST, "invalid_idempotency_key"))?
        .to_owned();
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > 180 || name.chars().any(char::is_control) {
        return Err(ApiError(StatusCode::BAD_REQUEST, "invalid_image_name"));
    }
    let _slot = app.upload_slots.try_acquire().map_err(|_| BUSY)?;
    let bytes = tokio::time::timeout(
        Duration::from_secs(60),
        to_bytes(request.into_body(), MAX_INPUT_BYTES),
    )
    .await
    .map_err(|_| ApiError(StatusCode::REQUEST_TIMEOUT, "upload_timed_out"))?
    .map_err(|_| ApiError(StatusCode::PAYLOAD_TOO_LARGE, "invalid_or_oversized_upload"))?;
    if bytes.is_empty() {
        return Err(ApiError(StatusCode::BAD_REQUEST, "empty_upload"));
    }
    let id = match store::reserve(
        &app.db,
        &owner,
        &key,
        name,
        &bytes,
        app.moderation_enabled
            .then_some(crate::moderation::IMAGE_BLOCK_LIMIT),
    )
    .await?
    {
        Reserve::Accepted(id) => id,
        Reserve::Full => return Err(ApiError(StatusCode::CONFLICT, "photo_quota_exceeded")),
        Reserve::KeyConflict => return Err(ApiError(StatusCode::CONFLICT, "idempotency_conflict")),
        Reserve::Busy => return Err(BUSY),
    };
    crate::images::WAKE.notify_one();
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({
            "id":id, "status_url":format!("{}/{id}",uri.path())
        })),
    ))
}

#[derive(Deserialize)]
struct Page {
    after: Option<String>,
}

#[derive(Serialize)]
struct PhotoPage {
    items: Vec<Photo>,
    next: Option<String>,
}

async fn list(app: &App, headers: &HeaderMap, page: Page, filter: &str) -> Result<Json<PhotoPage>> {
    let owner = auth::owner(app, headers, false).await?;
    let after = page.after.unwrap_or_default();
    if !after.is_empty() && !store::valid_uuid(&after) {
        return Err(ApiError(StatusCode::BAD_REQUEST, "invalid_cursor"));
    }
    let mut items: Vec<Photo> = sqlx::query_as(&format!(
        "SELECT id, CASE WHEN state='approved' THEN coalesce(
            (SELECT json_extract(body,'$.title') FROM edits WHERE target_type='photo'
             AND target_id=uploads.id AND state='approved' ORDER BY seq DESC LIMIT 1),
            '名称审核中') ELSE name END AS name,state,bytes,width,height,failure,review_reason
         FROM uploads WHERE owner=? AND id>? AND {filter} ORDER BY id LIMIT 101"
    ))
    .bind(owner)
    .bind(after)
    .fetch_all(&app.db)
    .await?;
    let next = if items.len() > 100 {
        items.pop();
        items.last().map(|item| item.id.clone())
    } else {
        None
    };
    Ok(Json(PhotoPage { items, next }))
}

async fn photos(
    State(app): State<Arc<App>>,
    Query(page): Query<Page>,
    headers: HeaderMap,
) -> Result<Json<PhotoPage>> {
    list(
        &app,
        &headers,
        page,
        "state='approved' AND EXISTS(
        SELECT 1 FROM edits WHERE target_type='photo' AND target_id=uploads.id AND state='approved'
    )",
    )
    .await
}

async fn uploads(
    State(app): State<Arc<App>>,
    Query(page): Query<Page>,
    headers: HeaderMap,
) -> Result<Json<PhotoPage>> {
    list(&app, &headers, page, "state NOT IN ('approved','deleted')").await
}

async fn upload_status(
    State(app): State<Arc<App>>,
    Path(ResourceId { id }): Path<ResourceId>,
    headers: HeaderMap,
) -> Result<Json<Photo>> {
    let owner = auth::owner(&app, &headers, false).await?;
    Ok(Json(
        store::photo(&app.db, &owner, &id).await?.ok_or(MISSING)?,
    ))
}

async fn delete_upload(
    State(app): State<Arc<App>>,
    Path(ResourceId { id }): Path<ResourceId>,
    headers: HeaderMap,
) -> Result<StatusCode> {
    let owner = auth::owner(&app, &headers, true).await?;
    let state: Option<String> = sqlx::query_scalar(
        "UPDATE uploads SET state=CASE WHEN state IN ('failed','deleted') THEN 'deleted' ELSE 'deleting' END,
             next_at=CASE WHEN state='deleting' THEN next_at ELSE unixepoch() END
         WHERE owner=? AND id=? AND state IN ('pending_review','approved','rejected','failed','deleting','deleted')
         RETURNING state"
    ).bind(&owner).bind(&id).fetch_optional(&app.db).await?;
    match state.as_deref() {
        Some("deleted") => Ok(StatusCode::NO_CONTENT),
        Some(_) => Ok(StatusCode::ACCEPTED),
        None if store::photo(&app.db, &owner, &id).await?.is_some() => {
            Err(ApiError(StatusCode::CONFLICT, "upload_in_progress"))
        }
        None => Err(MISSING),
    }
}

pub async fn private_webp(app: &App, object: Option<(String, i64)>) -> Result<Response> {
    let (object, bytes) = object.ok_or(MISSING)?;
    let slot = Arc::clone(&app.read_slots)
        .try_acquire_owned()
        .map_err(|_| BUSY)?;
    let upstream = app
        .images
        .content(&object, bytes as u64)
        .await
        .map_err(|error| {
            tracing::warn!(%error, "Could not retrieve stored image");
            ApiError(StatusCode::BAD_GATEWAY, "image_unavailable")
        })?;
    let stream = futures_util::stream::try_unfold(
        (upstream, bytes as usize, slot),
        |(mut upstream, remaining, slot)| async move {
            match upstream.chunk().await? {
                Some(chunk) if chunk.len() <= remaining => {
                    let remaining = remaining - chunk.len();
                    Ok(Some((chunk, (upstream, remaining, slot))))
                }
                None if remaining == 0 => Ok(None),
                _ => Err(anyhow::anyhow!("Stored image length changed")),
            }
        },
    );
    Ok((
        [
            (header::CONTENT_TYPE, "image/webp".to_owned()),
            (header::CONTENT_LENGTH, bytes.to_string()),
            (header::CACHE_CONTROL, "private, no-store".to_owned()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
        ],
        Body::from_stream(stream),
    )
        .into_response())
}

#[derive(Deserialize, Default)]
pub struct MediaQuery {
    variant: Option<String>,
}

impl MediaQuery {
    // The calling query always checks the parent photo's current viewing permissions.
    pub fn projection(&self) -> Result<&'static str> {
        match self.variant.as_deref() {
            None | Some("original") => Ok("u.object_id,u.bytes"),
            Some("thumbnail") => Ok("(SELECT t.object_id FROM thumbnails t WHERE t.photo_id=u.id AND t.state='ready'),
                                     (SELECT t.bytes FROM thumbnails t WHERE t.photo_id=u.id AND t.state='ready')"),
            _ => Err(MISSING),
        }
    }
}

async fn photo_content(
    State(app): State<Arc<App>>,
    Path(ResourceId { id }): Path<ResourceId>,
    headers: HeaderMap,
    Query(query): Query<MediaQuery>,
) -> Result<Response> {
    let owner = auth::owner(&app, &headers, false).await?;
    let object: Option<(Option<String>,Option<i64>)> = sqlx::query_as(&format!(
        "SELECT {} FROM uploads u WHERE u.id=? AND u.owner=? AND u.state='approved'
         AND EXISTS(SELECT 1 FROM edits WHERE target_type='photo' AND target_id=u.id AND state='approved')", query.projection()?))
    .bind(id)
    .bind(owner)
    .fetch_optional(&app.db)
    .await?;
    private_webp(&app, object.and_then(|(id, bytes)| id.zip(bytes))).await
}

pub fn reviewer(app: &App, headers: &HeaderMap) -> Result<()> {
    let expected = app.review_digest.as_ref().ok_or(ApiError(
        StatusCode::SERVICE_UNAVAILABLE,
        "review_not_configured",
    ))?;
    let actual = store::digest(bearer(headers)?.as_bytes());
    if bool::from(expected.as_bytes().ct_eq(actual.as_bytes())) {
        Ok(())
    } else {
        Err(UNAUTHORIZED)
    }
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ReviewClaim {
    pub id: String,
    pub lease: String,
    expires_at: i64,
    pub bytes: i64,
    pub width: i64,
    pub height: i64,
    #[serde(skip)]
    pub object_id: String,
}

pub async fn claim_image(
    db: &sqlx::SqlitePool,
    automatic: bool,
    automatic_enabled: bool,
) -> Result<Option<ReviewClaim>> {
    let claim = sqlx::query_as(
        "UPDATE uploads SET review_lease=?,review_until=unixepoch()+?
         WHERE id=(SELECT u.id FROM uploads u LEFT JOIN moderation_jobs m
           ON m.kind='image' AND m.target_id=u.id
           WHERE u.state='pending_review' AND (u.review_until IS NULL OR u.review_until<=unixepoch())
           AND CASE WHEN ? THEN coalesce(m.blocked,0)=0 ELSE NOT ? OR m.remote_id IS NULL END
           ORDER BY u.created_at,u.id LIMIT 1)
         RETURNING id,review_lease AS lease,review_until AS expires_at,bytes,width,height,object_id",
    )
    .bind(store::uuid())
    .bind(REVIEW_SECONDS)
    .bind(automatic)
    .bind(automatic_enabled)
    .fetch_optional(db).await?;
    Ok(claim)
}

async fn review_claim(State(app): State<Arc<App>>, headers: HeaderMap) -> Result<Response> {
    reviewer(&app, &headers)?;
    Ok(
        match claim_image(&app.db, false, app.moderation_enabled).await? {
            Some(claim) => Json(claim).into_response(),
            None => StatusCode::NO_CONTENT.into_response(),
        },
    )
}

async fn review_content(
    State(app): State<Arc<App>>,
    Path((id, lease)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<Response> {
    reviewer(&app, &headers)?;
    let object = sqlx::query_as(
        "SELECT object_id, bytes FROM uploads WHERE id=? AND review_lease=? AND state='pending_review' AND review_until>unixepoch()"
    ).bind(id).bind(lease).fetch_optional(&app.db).await?;
    private_webp(&app, object).await
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Approved,
    Rejected,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewResult {
    pub decision: Decision,
    pub reason: Option<String>,
}

impl Decision {
    pub fn state(&self) -> &'static str {
        match self {
            Self::Approved => "approved",
            Self::Rejected => "rejected",
        }
    }
}

impl ReviewResult {
    pub fn validate(&self) -> Result<()> {
        if self
            .reason
            .as_ref()
            .is_some_and(|reason| reason.chars().count() > 500)
        {
            return Err(ApiError(StatusCode::BAD_REQUEST, "review_reason_too_long"));
        }
        Ok(())
    }
}

async fn review_result(
    State(app): State<Arc<App>>,
    Path((id, lease)): Path<(String, String)>,
    headers: HeaderMap,
    Json(result): Json<ReviewResult>,
) -> Result<StatusCode> {
    reviewer(&app, &headers)?;
    complete_image(&app.db, &id, &lease, &result).await
}

pub async fn complete_image(
    db: &sqlx::SqlitePool,
    id: &str,
    lease: &str,
    result: &ReviewResult,
) -> Result<StatusCode> {
    result.validate()?;
    let state = result.decision.state();
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let done = sqlx::query(
        "UPDATE uploads SET state=?,review_reason=?
        WHERE id=? AND review_lease=? AND state='pending_review' AND review_until>unixepoch()",
    )
    .bind(state)
    .bind(&result.reason)
    .bind(id)
    .bind(lease)
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 1 {
        if state == "approved" {
            sqlx::query("INSERT OR IGNORE INTO thumbnails(photo_id,request_key) VALUES (?,?)")
                .bind(id)
                .bind(store::uuid())
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("DELETE FROM moderation_jobs WHERE kind='image' AND target_id=?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        crate::images::THUMB_WAKE.notify_one();
        return Ok(StatusCode::NO_CONTENT);
    }
    let replay: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM uploads
        WHERE id=? AND review_lease=? AND state=? AND review_reason IS ?)",
    )
    .bind(id)
    .bind(lease)
    .bind(state)
    .bind(&result.reason)
    .fetch_one(&mut *tx)
    .await?;
    if replay {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError(StatusCode::CONFLICT, "review_lease_inactive"))
    }
}
