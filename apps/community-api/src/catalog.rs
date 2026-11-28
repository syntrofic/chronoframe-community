use crate::{
    api::{
        ApiError, App, Decision, MISSING, ResourceId, Result, ReviewResult, private_webp, reviewer,
    },
    auth,
    edits::{self, AlbumDraft, Projection, Text, View},
    metadata::SourceFacts,
    profile, store,
};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, SqlitePool};
use std::{collections::HashSet, sync::Arc};

const GALLERY_MISSING: ApiError = ApiError(StatusCode::NOT_FOUND, "gallery_not_found");
const ALBUM_MISSING: ApiError = ApiError(StatusCode::NOT_FOUND, "album_not_found");
const INVALID_DRAFT: ApiError =
    ApiError(StatusCode::UNPROCESSABLE_ENTITY, "invalid_content_fields");

#[derive(FromRow)]
struct PhotoRow {
    id: String,
    state: String,
    created_at: i64,
    bytes: Option<i64>,
    width: Option<i64>,
    height: Option<i64>,
    failure: Option<String>,
    image_reason: Option<String>,
    source: Option<String>,
    thumbnail_ready: bool,
    thumbnail_hash: Option<String>,
    #[sqlx(flatten)]
    edit: Projection,
}

#[derive(Serialize)]
struct PhotoView {
    id: String,
    state: String,
    created_at: i64,
    ready: bool,
    thumbnail_ready: bool,
    thumbnail_hash: Option<String>,
    bytes: Option<i64>,
    width: Option<i64>,
    height: Option<i64>,
    failure: Option<String>,
    image_reason: Option<String>,
    source: Option<SourceFacts>,
    text: View<Text>,
}

impl PhotoRow {
    fn view(self, own: bool) -> Result<PhotoView> {
        let text = if own {
            self.edit.owner()
        } else {
            self.edit.public()
        }
        .map_err(ApiError::internal)?;
        let ready = self.state == "approved" && text.published.is_some();
        let mut source = self
            .source
            .as_deref()
            .filter(|_| ready)
            .map(serde_json::from_str::<SourceFacts>)
            .transpose()
            .map_err(ApiError::internal)?;
        if let Some(facts) = &mut source {
            facts.prepare_display();
            if !own {
                facts.hide_location();
            }
        }
        Ok(PhotoView {
            id: self.id,
            state: self.state,
            created_at: self.created_at,
            ready,
            thumbnail_ready: ready && self.thumbnail_ready,
            thumbnail_hash: self
                .thumbnail_hash
                .filter(|_| ready && self.thumbnail_ready),
            bytes: self.bytes,
            width: self.width,
            height: self.height,
            failure: if own { self.failure } else { None },
            image_reason: if own { self.image_reason } else { None },
            source,
            text,
        })
    }
}

const PHOTO_QUERY: &str = "
    SELECT EXISTS(SELECT 1 FROM thumbnails t WHERE t.photo_id=u.id AND t.state='ready') AS thumbnail_ready,
           (SELECT lower(hex(h.hash)) FROM thumbnail_hashes h WHERE h.photo_id=u.id) AS thumbnail_hash, u.id,u.state,u.created_at,u.bytes,u.width,u.height,u.failure,u.review_reason AS image_reason,f.body AS source,";
const PHOTO_FROM: &str = " FROM uploads u LEFT JOIN source_facts f ON f.photo_id=u.id ";

#[derive(Deserialize)]
pub struct Page {
    after: Option<String>,
}

pub async fn library(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(page): Query<Page>,
) -> Result<Json<Value>> {
    let owner = auth::owner(&app, &headers, false).await?;
    let after = page.after.unwrap_or_default();
    if !after.is_empty() && !store::valid_uuid(&after) {
        return Err(ApiError(StatusCode::BAD_REQUEST, "invalid_cursor"));
    }
    let mut rows: Vec<PhotoRow> = sqlx::query_as(&format!(
        "{PHOTO_QUERY} {} {PHOTO_FROM} {} WHERE u.owner=? AND u.id>? AND u.state!='deleted' ORDER BY u.id LIMIT 101",
        edits::EDIT_PROJECTION, edits::PHOTO_EDITS,
    )).bind(owner).bind(after).fetch_all(&app.db).await?;
    let next = if rows.len() > 100 {
        rows.pop();
        rows.last().map(|row| row.id.clone())
    } else {
        None
    };
    let items: Vec<_> = rows
        .into_iter()
        .map(|row| row.view(true))
        .collect::<Result<_>>()?;
    Ok(Json(json!({"items":items,"next":next})))
}

pub async fn library_version(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
) -> Result<Json<Value>> {
    let owner = auth::owner(&app, &headers, false).await?;
    let revision: Option<i64> =
        sqlx::query_scalar("SELECT revision FROM library_versions WHERE owner=?")
            .bind(owner)
            .fetch_optional(&app.db)
            .await?;
    Ok(Json(json!({"revision":revision.unwrap_or(0)})))
}

pub async fn recent(State(app): State<Arc<App>>, headers: HeaderMap) -> Result<Json<Value>> {
    let owner = auth::owner(&app, &headers, false).await?;
    let rows: Vec<PhotoRow> = sqlx::query_as(&format!(
        "{PHOTO_QUERY} {} {PHOTO_FROM} {} WHERE u.owner=? AND u.state!='deleted' ORDER BY u.created_at DESC,u.id LIMIT 6",
        edits::EDIT_PROJECTION, edits::PHOTO_EDITS,
    )).bind(owner).fetch_all(&app.db).await?;
    let items = rows
        .into_iter()
        .map(|row| row.view(true))
        .collect::<Result<Vec<_>>>()?;
    Ok(Json(json!({"items":items})))
}

pub async fn edit_photo(
    State(app): State<Arc<App>>,
    Path(ResourceId { id }): Path<ResourceId>,
    headers: HeaderMap,
    Json(input): Json<Text>,
) -> Result<(StatusCode, Json<Value>)> {
    let owner = auth::owner(&app, &headers, true).await?;
    let draft = input.normalize().ok_or(INVALID_DRAFT)?;
    let mut tx = app.db.begin_with("BEGIN IMMEDIATE").await?;
    let eligible: Option<bool> = sqlx::query_scalar(
        "SELECT state!='queued' OR EXISTS(SELECT 1 FROM source_facts WHERE photo_id=u.id)
         FROM uploads u WHERE id=? AND owner=? AND state NOT IN ('deleted','deleting','failed')",
    )
    .bind(&id)
    .bind(owner)
    .fetch_optional(&mut *tx)
    .await?;
    if !eligible.ok_or(MISSING)? {
        return Err(ApiError(StatusCode::CONFLICT, "photo_preparing"));
    }
    let revision = edits::replace(&mut tx, "photo", &id, &draft)
        .await
        .map_err(ApiError::internal)?;
    tx.commit().await?;
    crate::moderation::EDIT_WAKE.notify_one();
    Ok((StatusCode::ACCEPTED, Json(json!({"revision_id":revision}))))
}

#[derive(FromRow)]
struct AlbumRow {
    id: String,
    withdrawal: bool,
    created_at: i64,
    #[sqlx(flatten)]
    edit: Projection,
}

#[derive(Serialize)]
struct AlbumView {
    id: String,
    shared: bool,
    created_at: i64,
    text: View<AlbumDraft>,
}

impl AlbumRow {
    fn view(self, own: bool) -> Result<AlbumView> {
        let text: View<AlbumDraft> = if own {
            self.edit.owner()
        } else {
            self.edit.public()
        }
        .map_err(ApiError::internal)?;
        let shared = !self.withdrawal && text.published.as_ref().is_some_and(|draft| draft.public);
        Ok(AlbumView {
            id: self.id,
            shared,
            created_at: self.created_at,
            text,
        })
    }
}

async fn albums_for(
    db: &SqlitePool,
    owner: &str,
    own: bool,
    include_members: bool,
) -> Result<Vec<AlbumView>> {
    let rows: Vec<AlbumRow> = sqlx::query_as(&format!(
        "SELECT a.id,a.withdrawal,a.created_at,{} FROM albums a {} WHERE a.owner=?
         AND (? OR (a.withdrawal=0 AND json_extract(approved.body,'$.public')=1))
         ORDER BY a.created_at DESC,a.id",
        edits::EDIT_PROJECTION,
        edits::ALBUM_EDITS,
    ))
    .bind(owner)
    .bind(own)
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|row| {
            let mut view = row.view(own)?;
            if !own
                && !include_members
                && let Some(published) = &mut view.text.published
            {
                published.photo_ids.clear();
            }
            Ok(view)
        })
        .collect()
}

pub async fn albums(State(app): State<Arc<App>>, headers: HeaderMap) -> Result<Json<Value>> {
    let owner = auth::owner(&app, &headers, false).await?;
    Ok(Json(
        json!({"items":albums_for(&app.db, &owner, true, true).await?}),
    ))
}

pub async fn user_albums(
    State(app): State<Arc<App>>,
    Path(user): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>> {
    require_public_gallery(&app.db, &user).await?;
    let own = is_owner(&app, &headers, &user).await?;
    Ok(Json(
        json!({"items":albums_for(&app.db, &user, own, false).await?, "own":own}),
    ))
}

async fn is_owner(app: &App, headers: &HeaderMap, user: &str) -> Result<bool> {
    match auth::owner(app, headers, false).await {
        Ok(viewer) => Ok(viewer == user),
        Err(error) if error.0 == StatusCode::UNAUTHORIZED => Ok(false),
        Err(error) => Err(error),
    }
}

async fn require_public_gallery(db: &SqlitePool, owner: &str) -> Result<()> {
    if profile::is_initialized(db, owner).await? {
        Ok(())
    } else {
        Err(GALLERY_MISSING)
    }
}

async fn save_album(
    app: &App,
    owner: &str,
    new: Option<String>,
    input: AlbumDraft,
) -> Result<Json<Value>> {
    let mut draft = input.normalize().ok_or(INVALID_DRAFT)?;
    let photos = serde_json::to_string(&draft.photo_ids).map_err(ApiError::internal)?;
    let mut tx = app.db.begin_with("BEGIN IMMEDIATE").await?;
    let owned: Vec<(String, String)> = sqlx::query_as(
        "SELECT u.id,u.state FROM json_each(?) x JOIN uploads u ON u.id=x.value
         WHERE u.owner=? ORDER BY x.key",
    )
    .bind(photos)
    .bind(owner)
    .fetch_all(&mut *tx)
    .await?;
    if owned.len() != draft.photo_ids.len() {
        return Err(ApiError(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_album_photos",
        ));
    }
    draft.photo_ids = owned
        .into_iter()
        .filter(|(_, state)| !matches!(state.as_str(), "deleting" | "deleted"))
        .map(|(id, _)| id)
        .collect();
    let id = if let Some(id) = new {
        let found = sqlx::query("UPDATE albums SET withdrawal=CASE WHEN ? THEN withdrawal ELSE 1 END WHERE id=? AND owner=?")
            .bind(draft.public).bind(&id).bind(owner).execute(&mut *tx).await?;
        if found.rows_affected() != 1 {
            return Err(ALBUM_MISSING);
        }
        id
    } else {
        let id = store::uuid();
        sqlx::query("INSERT INTO albums(id,owner) VALUES (?,?)")
            .bind(&id)
            .bind(owner)
            .execute(&mut *tx)
            .await?;
        id
    };
    if let Some(slug) = &draft.slug {
        sqlx::query("INSERT OR IGNORE INTO album_paths(owner,slug,album_id) VALUES (?,?,?)")
            .bind(owner)
            .bind(slug)
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        let reserved: String =
            sqlx::query_scalar("SELECT album_id FROM album_paths WHERE owner=? AND slug=?")
                .bind(owner)
                .bind(slug)
                .fetch_one(&mut *tx)
                .await?;
        if reserved != id {
            return Err(ApiError(StatusCode::CONFLICT, "album_slug_taken"));
        }
    }
    let revision = edits::replace(&mut tx, "album", &id, &draft)
        .await
        .map_err(ApiError::internal)?;
    tx.commit().await?;
    crate::moderation::EDIT_WAKE.notify_one();
    Ok(Json(json!({"id":id,"revision_id":revision})))
}

pub async fn create_album(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Json(draft): Json<AlbumDraft>,
) -> Result<(StatusCode, Json<Value>)> {
    let owner = auth::owner(&app, &headers, true).await?;
    Ok((
        StatusCode::ACCEPTED,
        save_album(&app, &owner, None, draft).await?,
    ))
}

pub async fn edit_album(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Path(ResourceId { id }): Path<ResourceId>,
    Json(draft): Json<AlbumDraft>,
) -> Result<(StatusCode, Json<Value>)> {
    let owner = auth::owner(&app, &headers, true).await?;
    Ok((
        StatusCode::ACCEPTED,
        save_album(&app, &owner, Some(id), draft).await?,
    ))
}

pub async fn delete_album(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Path(ResourceId { id }): Path<ResourceId>,
) -> Result<StatusCode> {
    let owner = auth::owner(&app, &headers, true).await?;
    let mut tx = app.db.begin_with("BEGIN IMMEDIATE").await?;
    let removed = sqlx::query("DELETE FROM albums WHERE id=? AND owner=?")
        .bind(&id)
        .bind(owner)
        .execute(&mut *tx)
        .await?;
    if removed.rows_affected() != 1 {
        return Err(ALBUM_MISSING);
    }
    sqlx::query("UPDATE edits SET state='superseded' WHERE target_type='album' AND target_id=? AND state='pending'")
        .bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddAlbumPhotos {
    photo_ids: Vec<String>,
}

pub async fn add_album_photos(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Path(ResourceId { id }): Path<ResourceId>,
    Json(input): Json<AddAlbumPhotos>,
) -> Result<Json<Value>> {
    let owner = auth::owner(&app, &headers, true).await?;
    if input.photo_ids.len() > store::PHOTO_LIMIT as usize
        || input.photo_ids.iter().any(|id| !store::valid_uuid(id))
    {
        return Err(INVALID_DRAFT);
    }
    let mut tx = app.db.begin_with("BEGIN IMMEDIATE").await?;
    let album: AlbumRow = sqlx::query_as(&format!(
        "SELECT a.id,a.withdrawal,a.created_at,{} FROM albums a {} WHERE a.id=? AND a.owner=?",
        edits::EDIT_PROJECTION,
        edits::ALBUM_EDITS,
    ))
    .bind(&id)
    .bind(&owner)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ALBUM_MISSING)?;
    let text = album.view(true)?.text;
    let mut draft = text.draft.or(text.published).ok_or(ALBUM_MISSING)?;
    let ids = serde_json::to_string(&input.photo_ids).map_err(ApiError::internal)?;
    let owned: HashSet<String> = sqlx::query_scalar(
        "SELECT u.id FROM json_each(?) x JOIN uploads u ON u.id=x.value
         WHERE u.owner=? AND u.state NOT IN ('deleted','deleting','failed')",
    )
    .bind(ids)
    .bind(owner)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    let current_ids = serde_json::to_string(&draft.photo_ids).map_err(ApiError::internal)?;
    draft.photo_ids = sqlx::query_scalar(
        "SELECT u.id FROM json_each(?) x JOIN uploads u ON u.id=x.value
         WHERE u.state NOT IN ('deleted','deleting') ORDER BY x.key",
    )
    .bind(current_ids)
    .fetch_all(&mut *tx)
    .await?;
    let mut members: HashSet<_> = draft.photo_ids.iter().cloned().collect();
    let (mut added, mut already_present, mut missing) = (0, 0, 0);
    for photo in input.photo_ids {
        if !owned.contains(&photo) {
            missing += 1;
        } else if members.insert(photo.clone()) {
            draft.photo_ids.push(photo);
            added += 1;
        } else {
            already_present += 1;
        }
    }
    if added > 0 {
        let draft = draft.normalize().ok_or(INVALID_DRAFT)?;
        edits::replace(&mut tx, "album", &id, &draft)
            .await
            .map_err(ApiError::internal)?;
    }
    tx.commit().await?;
    crate::moderation::EDIT_WAKE.notify_one();
    Ok(Json(
        json!({"added":added,"alreadyPresent":already_present,"missing":missing}),
    ))
}

pub async fn album(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Path((user, id)): Path<(String, String)>,
) -> Result<Json<Value>> {
    let user = if store::valid_uuid(&user) {
        user
    } else {
        store::account_id(&app.db, &user)
            .await?
            .ok_or(GALLERY_MISSING)?
    };
    require_public_gallery(&app.db, &user).await?;
    let own = is_owner(&app, &headers, &user).await?;
    let row: AlbumRow = sqlx::query_as(&format!(
        "SELECT a.id,a.withdrawal,a.created_at,{} FROM albums a {}
         WHERE a.id=? AND a.owner=? AND (? OR (a.withdrawal=0 AND json_extract(approved.body,'$.public')=1))",
        edits::EDIT_PROJECTION, edits::ALBUM_EDITS,
    )).bind(&id).bind(&user).bind(own).fetch_optional(&app.db).await?.ok_or(ALBUM_MISSING)?;
    let mut view = row.view(own)?;
    let photo_ids = view
        .text
        .published
        .as_ref()
        .or(view.text.draft.as_ref())
        .map(|draft| draft.photo_ids.as_slice())
        .unwrap_or_default();
    let ids = serde_json::to_string(photo_ids).map_err(ApiError::internal)?;
    let rows: Vec<PhotoRow> = sqlx::query_as(&format!(
        "{PHOTO_QUERY} {} {PHOTO_FROM} {} JOIN json_each(?) x ON x.value=u.id
         WHERE u.owner=? AND u.state NOT IN ('deleted','deleting')
         AND (? OR (u.state='approved' AND approved.seq IS NOT NULL)) ORDER BY x.key",
        edits::EDIT_PROJECTION,
        edits::PHOTO_EDITS,
    ))
    .bind(&ids)
    .bind(&user)
    .bind(own)
    .fetch_all(&app.db)
    .await?;
    let photos: Vec<_> = rows
        .into_iter()
        .map(|row| row.view(own))
        .collect::<Result<_>>()?;
    if !own && let Some(published) = &mut view.text.published {
        published.photo_ids.clear();
    }
    // Only count members of the album revision this visitor was allowed to read.
    // Pending photos disclose neither their IDs nor user-provided metadata.
    let (images, text): (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE u.state IN ('queued','converting','pending_review')),
                count(*) FILTER (WHERE u.state='approved' AND NOT EXISTS
                    (SELECT 1 FROM edits WHERE target_type='photo' AND target_id=u.id AND state IN ('approved','rejected')))
         FROM json_each(?) member JOIN uploads u ON u.id=member.value WHERE u.owner=?"
    ).bind(ids).bind(user).fetch_one(&app.db).await?;
    Ok(Json(
        json!({"album":view,"photos":photos,"own":own,"pending":{"images":images,"text":text}}),
    ))
}

// A guest can find a photo through any currently shared, approved album that contains it.
const SHARED_PHOTO: &str = "EXISTS (
    SELECT 1 FROM albums a
    JOIN edits revision ON revision.seq=(SELECT max(seq) FROM edits
        WHERE target_type='album' AND target_id=a.id AND state='approved')
    JOIN json_each(json_extract(revision.body,'$.photo_ids')) member ON member.value=u.id
    WHERE a.owner=u.owner AND a.withdrawal=0 AND json_extract(revision.body,'$.public')=1
)";

pub async fn resolve_album(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Path((user, segment)): Path<(String, String)>,
) -> Result<Json<Value>> {
    let owner = store::account_id(&app.db, &user)
        .await?
        .ok_or(ALBUM_MISSING)?;
    require_public_gallery(&app.db, &owner).await?;
    let own = is_owner(&app, &headers, &owner).await?;
    let found: Option<(String, String)> = sqlx::query_as(
        "SELECT a.id,coalesce(json_extract(current.body,'$.slug'),a.id) FROM albums a
         JOIN edits current ON current.seq=(SELECT max(seq) FROM edits WHERE target_type='album' AND target_id=a.id AND state='approved')
         WHERE a.owner=? AND (? OR (a.withdrawal=0 AND json_extract(current.body,'$.public')=1))
         AND (a.id=? OR EXISTS(SELECT 1 FROM album_paths p JOIN edits e ON e.target_type='album' AND e.target_id=p.album_id
             WHERE p.owner=a.owner AND p.album_id=a.id AND p.slug=? AND e.state='approved' AND json_extract(e.body,'$.slug')=p.slug))"
    ).bind(owner).bind(own).bind(&segment).bind(&segment).fetch_optional(&app.db).await?;
    let (id, slug) = found.ok_or(ALBUM_MISSING)?;
    Ok(Json(
        json!({"albumId":id,"slug":slug,"isCanonical":segment==slug,"redirectCode":302}),
    ))
}

pub async fn legacy_name(
    State(app): State<Arc<App>>,
    Path(owner): Path<String>,
) -> Result<Json<Value>> {
    require_public_gallery(&app.db, &owner).await?;
    let username = store::account_name(&app.db, &owner)
        .await?
        .ok_or(GALLERY_MISSING)?;
    Ok(Json(json!({"username":username})))
}

pub async fn gallery(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Path(user): Path<String>,
) -> Result<Json<Value>> {
    let username = store::canonical_username(&user).ok_or(GALLERY_MISSING)?;
    let owner = store::account_id(&app.db, &username)
        .await?
        .ok_or(GALLERY_MISSING)?;
    require_public_gallery(&app.db, &owner).await?;
    let own = is_owner(&app, &headers, &owner).await?;
    let rows: Vec<PhotoRow> = sqlx::query_as(&format!(
        "{PHOTO_QUERY} {} {PHOTO_FROM} {} WHERE u.owner=? AND u.state='approved'
        AND approved.seq IS NOT NULL AND (? OR {SHARED_PHOTO}) ORDER BY u.created_at DESC,u.id",
        edits::EDIT_PROJECTION,
        edits::PHOTO_EDITS,
    ))
    .bind(&owner)
    .bind(own)
    .fetch_all(&app.db)
    .await?;
    let photos = rows
        .into_iter()
        .map(|row| row.view(own))
        .collect::<Result<Vec<_>>>()?;
    let visible: HashSet<&str> = photos.iter().map(|photo| photo.id.as_str()).collect();
    let mut albums = albums_for(&app.db, &owner, own, true).await?;
    for album in &mut albums {
        // Public browsing displays only published revisions, even for an owner.
        if let Some(draft) = &mut album.text.published {
            draft.photo_ids.retain(|id| visible.contains(id.as_str()));
        }
        album.text.draft = None;
    }
    let gallery_profile = profile::public_profile(&app.db, &owner, &username)
        .await?
        .ok_or(GALLERY_MISSING)?;
    Ok(Json(
        json!({"username":username,"own":own,"profile":gallery_profile,"photos":photos,"albums":albums}),
    ))
}

pub async fn gallery_image(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(query): Query<crate::api::MediaQuery>,
    Path((user, photo)): Path<(String, String)>,
) -> Result<Response> {
    let owner = store::account_id(&app.db, &user)
        .await?
        .ok_or(GALLERY_MISSING)?;
    require_public_gallery(&app.db, &owner).await?;
    let own = is_owner(&app, &headers, &owner).await?;
    let object: Option<(Option<String>, Option<i64>)> = sqlx::query_as(&format!(
        "SELECT {} FROM uploads u
         WHERE u.id=? AND u.owner=? AND u.state='approved'
         AND EXISTS(SELECT 1 FROM edits WHERE target_type='photo' AND target_id=u.id AND state='approved')
         AND (? OR {SHARED_PHOTO})",query.projection()?
    )).bind(photo).bind(owner).bind(own).fetch_optional(&app.db).await?;
    private_webp(&app, object.and_then(|(id, bytes)| id.zip(bytes))).await
}

pub async fn album_image(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(query): Query<crate::api::MediaQuery>,
    Path((user, id, photo)): Path<(String, String, String)>,
) -> Result<Response> {
    let user = if store::valid_uuid(&user) {
        user
    } else {
        store::account_id(&app.db, &user)
            .await?
            .ok_or(GALLERY_MISSING)?
    };
    require_public_gallery(&app.db, &user).await?;
    let own = is_owner(&app, &headers, &user).await?;
    let object: Option<(Option<String>, Option<i64>)> = sqlx::query_as(&format!(
        "SELECT {} FROM albums a {} JOIN json_each(json_extract(approved.body,'$.photo_ids')) x
         JOIN uploads u ON u.id=x.value AND u.owner=a.owner
         WHERE a.id=? AND a.owner=? AND u.id=? AND u.state='approved'
         AND EXISTS(SELECT 1 FROM edits WHERE target_type='photo' AND target_id=u.id AND state='approved')
         AND (? OR (a.withdrawal=0 AND json_extract(approved.body,'$.public')=1))",
        query.projection()?, edits::ALBUM_EDITS,
    )).bind(id).bind(user).bind(photo).bind(own).fetch_optional(&app.db).await?;
    private_webp(&app, object.and_then(|(id, bytes)| id.zip(bytes))).await
}

#[derive(FromRow)]
pub struct EditClaim {
    pub id: String,
    pub target_type: String,
    pub target_id: String,
    pub body: String,
    pub lease: String,
    pub expires_at: i64,
}

pub async fn claim_edit(
    db: &SqlitePool,
    automatic: bool,
    automatic_enabled: bool,
) -> Result<Option<EditClaim>> {
    let row = sqlx::query_as(
        "UPDATE edits SET review_lease=?,review_until=unixepoch()+?
         WHERE seq=(SELECT e.seq FROM edits e LEFT JOIN moderation_jobs m
           ON m.kind='edit' AND m.target_id=e.id
           WHERE e.state='pending' AND (e.review_until IS NULL OR e.review_until<=unixepoch())
           AND (e.target_type='album' OR EXISTS(SELECT 1 FROM uploads u WHERE u.id=e.target_id
             AND CASE WHEN ? THEN u.state IN ('queued','converting','pending_review','approved','rejected') AND EXISTS(SELECT 1 FROM source_facts WHERE photo_id=u.id)
               ELSE u.state NOT IN ('failed','deleted','deleting') END))
           AND CASE WHEN ? THEN coalesce(m.blocked,0)=0 ELSE NOT ? OR m.remote_id IS NULL END
           ORDER BY e.seq LIMIT 1)
         RETURNING id,target_type,target_id,body,review_lease AS lease,review_until AS expires_at",
    )
    .bind(store::uuid())
    .bind(store::REVIEW_SECONDS)
    .bind(automatic)
    .bind(automatic)
    .bind(automatic_enabled)
    .fetch_optional(db)
    .await?;
    Ok(row)
}

pub async fn claim(State(app): State<Arc<App>>, headers: HeaderMap) -> Result<Response> {
    reviewer(&app, &headers)?;
    let Some(task) = claim_edit(&app.db, false, app.moderation_enabled).await? else {
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    let content: Value = serde_json::from_str(&task.body).map_err(ApiError::internal)?;
    let facts = if task.target_type == "photo" {
        let data: Option<String> =
            sqlx::query_scalar("SELECT body FROM source_facts WHERE photo_id=?")
                .bind(&task.target_id)
                .fetch_optional(&app.db)
                .await?;
        data.as_deref()
            .map(serde_json::from_str::<SourceFacts>)
            .transpose()
            .map_err(ApiError::internal)?
            .map(|mut facts| {
                facts.hide_location();
                facts
            })
    } else {
        None
    };
    Ok(Json(
        json!({"id":task.id,"type":task.target_type,"target_id":task.target_id,
        "content":content,"source":facts,"lease":task.lease,"expires_at":task.expires_at}),
    )
    .into_response())
}

pub async fn review(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Path((id, lease)): Path<(String, String)>,
    Json(result): Json<ReviewResult>,
) -> Result<StatusCode> {
    reviewer(&app, &headers)?;
    complete_edit(&app.db, &id, &lease, &result).await
}

pub async fn complete_edit(
    db: &SqlitePool,
    id: &str,
    lease: &str,
    result: &ReviewResult,
) -> Result<StatusCode> {
    result.validate()?;
    let state = result.decision.state();
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let changed: Option<(String,String)> = sqlx::query_as(
        "UPDATE edits SET state=?,reason=? WHERE id=? AND review_lease=? AND state='pending' AND review_until>unixepoch()
         AND (target_type='album' OR EXISTS(SELECT 1 FROM uploads u WHERE u.id=edits.target_id AND u.state NOT IN ('failed','deleted','deleting')))
         RETURNING target_type,target_id"
    ).bind(state).bind(&result.reason).bind(id).bind(lease).fetch_optional(&mut *tx).await?;
    if let Some((kind, target)) = changed {
        if kind == "album" && matches!(result.decision, Decision::Approved) {
            sqlx::query("UPDATE albums SET withdrawal=0 WHERE id=?")
                .bind(target)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("DELETE FROM moderation_jobs WHERE kind='edit' AND target_id=?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(StatusCode::NO_CONTENT);
    }
    let replay: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM edits WHERE id=? AND review_lease=? AND state=? AND reason IS ?)",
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
