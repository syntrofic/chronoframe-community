mod thumbnails;
use crate::objects::Objects;
use crate::store::{MAX_WEBP_BYTES, WORK_LEASE_SECONDS, valid_uuid};
use anyhow::{Context, Result, ensure};
use axum::body::Bytes;
use reqwest::{Client, RequestBuilder, Response, StatusCode, Url};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{FromRow, SqlitePool};
use std::time::{Duration, Instant};
pub use thumbnails::thumbnail_worker;
use tokio::sync::Mutex;

pub static WAKE: tokio::sync::Notify = tokio::sync::Notify::const_new();
pub static THUMB_WAKE: tokio::sync::Notify = tokio::sync::Notify::const_new();
pub const THUMB_BYTES: i64 = 200_000;
const THUMB_EDGE: i64 = 720;

pub struct ImageService {
    base_url: Url,
    client: Client,
    name: String,
    password: String,
    token: Mutex<Option<(String, Instant)>>,
    pub objects: Objects,
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
}

#[derive(Deserialize)]
struct Submitted {
    job_id: String,
}

#[derive(Deserialize)]
struct Job {
    status: String,
    poll_after_ms: Option<u64>,
    result: Option<JobResult>,
    error: Option<ServiceError>,
}

#[derive(Deserialize)]
struct JobResult {
    #[serde(rename = "type")]
    kind: String,
    format: String,
    content_type: String,
    bytes: i64,
    width: i64,
    height: i64,
    download_url: String,
}

#[derive(Deserialize)]
struct ServiceError {
    code: String,
}

pub struct ConvertedImage {
    pub object_id: String,
    pub bytes: i64,
    pub width: i64,
    pub height: i64,
}

/// What happened to a finished conversion result.
enum Kept {
    Stored(ConvertedImage),
    Invalid,
    Expired,
}

/// A stable object ID for one conversion, so a retried store overwrites the same key.
fn derived_id(kind: &str, seed: &str) -> String {
    let digest = Sha256::digest(format!("{kind}\n{seed}"));
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&digest[..16]);
    uuid::Builder::from_random_bytes(bytes)
        .into_uuid()
        .to_string()
}

impl ImageService {
    pub fn new(base_url: &str, name: String, password: String, objects: Objects) -> Result<Self> {
        let base_url = Url::parse(base_url)?;
        ensure!(
            matches!(base_url.scheme(), "http" | "https")
                && base_url.host().is_some()
                && base_url.path() == "/"
                && base_url.username().is_empty()
                && base_url.password().is_none()
                && base_url.query().is_none()
                && base_url.fragment().is_none(),
            "IMAGE_SERVICE_URL must be an HTTP(S) origin"
        );
        ensure!(
            !name.is_empty() && !password.is_empty(),
            "Image service credentials are required"
        );
        Ok(Self {
            base_url,
            client: Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(25))
                .build()?,
            name,
            password,
            token: Mutex::new(None),
            objects,
        })
    }

    fn source(&self, key: String) -> serde_json::Value {
        json!({"bucket": self.objects.bucket, "key": key})
    }

    /// Removes an original that the image service no longer needs. Failures only leak a temporary object.
    async fn forget_source(&self, id: &str) {
        if let Err(error) = self.objects.delete(&self.objects.source_key(id)).await {
            tracing::warn!(%error, "Could not remove a processed original");
        }
    }

    /// Checks a finished result, downloads it, and stores it as a private object.
    async fn keep(
        &self,
        result: &JobResult,
        object_id: &str,
        max_bytes: i64,
        max_edge: i64,
    ) -> Result<Kept> {
        let valid = result.kind == "temporary"
            && result.format == "webp"
            && result.content_type == "image/webp"
            && (1..=max_bytes).contains(&result.bytes)
            && (1..=max_edge).contains(&result.width)
            && (1..=max_edge).contains(&result.height)
            && result
                .download_url
                .strip_prefix("/v1/jobs/")
                .and_then(|rest| rest.strip_suffix("/result"))
                .is_some_and(valid_uuid);
        if !valid {
            return Ok(Kept::Invalid);
        }
        let endpoint = self.base_url.join(&result.download_url[1..])?;
        let response = self
            .request(|client| {
                client
                    .get(endpoint.clone())
                    .timeout(Duration::from_secs(120))
            })
            .await?;
        if matches!(response.status().as_u16(), 404 | 410) {
            return Ok(Kept::Expired);
        }
        let response = response.error_for_status()?;
        ensure!(
            response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .is_some_and(|value| value == "image/webp"),
            "Unexpected result type"
        );
        let body = response.bytes().await?;
        ensure!(body.len() as i64 == result.bytes, "Result length changed");
        self.objects
            .put(&self.objects.image_key(object_id), body, "image/webp")
            .await?;
        Ok(Kept::Stored(ConvertedImage {
            object_id: object_id.to_owned(),
            bytes: result.bytes,
            width: result.width,
            height: result.height,
        }))
    }

    pub async fn convert_avatar(&self, request_key: &str, source: Bytes) -> Result<ConvertedImage> {
        let key = self.objects.source_key(request_key);
        self.objects
            .put(&key, source, "application/octet-stream")
            .await?;
        let converted = self.convert_avatar_source(request_key, key).await;
        self.forget_source(request_key).await;
        converted
    }

    async fn convert_avatar_source(
        &self,
        request_key: &str,
        key: String,
    ) -> Result<ConvertedImage> {
        let endpoint = self.base_url.join("v1/jobs")?;
        let options = json!({
            "format":"webp",
            "compression":{"max_edge":512,"first_quality":82,"max_bytes":200_000},
            "source": self.source(key)
        });
        let response = self
            .request(|client| {
                client
                    .post(endpoint.clone())
                    .header("Idempotency-Key", request_key)
                    .json(&options)
            })
            .await?;
        if !response.status().is_success() {
            let code = service_failure(
                response
                    .json::<serde_json::Value>()
                    .await
                    .ok()
                    .and_then(|body| body["error"]["code"].as_str().map(str::to_owned)),
            );
            anyhow::bail!(code);
        }
        let submitted: Submitted = response.json().await?;
        ensure!(valid_uuid(&submitted.job_id), "Invalid avatar job ID");
        for _ in 0..75 {
            let Some(job) = self.job(&submitted.job_id).await? else {
                tokio::time::sleep(Duration::from_secs(2)).await;
                continue;
            };
            match job.status.as_str() {
                "succeeded" => {
                    let result = job.result.context("Missing avatar conversion result")?;
                    return match self
                        .keep(&result, &derived_id("avatar", request_key), 200_000, 512)
                        .await?
                    {
                        Kept::Stored(image) => Ok(image),
                        Kept::Invalid => anyhow::bail!("Invalid converted avatar"),
                        Kept::Expired => anyhow::bail!("avatar_result_expired"),
                    };
                }
                "failed" | "canceled" | "expired" => {
                    anyhow::bail!(service_failure(job.error.map(|error| error.code)))
                }
                _ => {
                    tokio::time::sleep(Duration::from_millis(if job.poll_after_ms == Some(0) {
                        100
                    } else {
                        1_000
                    }))
                    .await;
                }
            }
        }
        anyhow::bail!("avatar_conversion_timed_out")
    }

    async fn access_token(&self) -> Result<String> {
        let mut token = self.token.lock().await;
        if let Some((value, until)) = &*token
            && *until > Instant::now()
        {
            return Ok(value.clone());
        }
        let issued: Token = self
            .client
            .post(self.base_url.join("v1/tokens")?)
            .json(&json!({"name":self.name,"password":self.password}))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        *token = Some((
            issued.access_token.clone(),
            Instant::now() + Duration::from_secs(3000),
        ));
        Ok(issued.access_token)
    }

    async fn request(&self, make: impl Fn(&Client) -> RequestBuilder) -> Result<Response> {
        let token = self.access_token().await?;
        let response = make(&self.client).bearer_auth(&token).send().await?;
        if response.status() != StatusCode::UNAUTHORIZED {
            return Ok(response);
        }
        {
            let mut cached = self.token.lock().await;
            if cached.as_ref().is_some_and(|(value, _)| *value == token) {
                *cached = None;
            }
        }
        Ok(make(&self.client)
            .bearer_auth(self.access_token().await?)
            .send()
            .await?)
    }

    pub async fn content(&self, object_id: &str, bytes: u64) -> Result<Response> {
        let response = self
            .objects
            .get(&self.objects.image_key(object_id))
            .await?
            .context("Stored image is missing")?;
        ensure!(
            response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .is_some_and(|value| value == "image/webp")
                && response.content_length() == Some(bytes)
                && (1..=MAX_WEBP_BYTES as u64).contains(&bytes),
            "Unexpected stored image type or size"
        );
        Ok(response)
    }

    async fn submit(&self, work: &Work, source: Bytes) -> Result<Result<String, String>> {
        let key = self.objects.source_key(&work.id);
        self.objects
            .put(&key, source, "application/octet-stream")
            .await?;
        let endpoint = self.base_url.join("v1/jobs")?;
        let mut options = json!({
            "format":"webp",
            "compression":{"max_bytes":MAX_WEBP_BYTES},
            "source": self.source(key)
        });
        if let Some(blocks) = work.max_blocks {
            options["compression"]["max_32px_blocks"] = json!(blocks);
        }
        if let Some(quality) = work.first_quality {
            options["compression"]["first_quality"] = json!(quality);
        }
        let response = self
            .request(|client| {
                client
                    .post(endpoint.clone())
                    .header("Idempotency-Key", &work.id)
                    .json(&options)
            })
            .await?;
        if matches!(response.status().as_u16(), 400 | 409 | 413 | 415 | 422) {
            let code = service_failure(
                response
                    .json::<serde_json::Value>()
                    .await
                    .ok()
                    .and_then(|body| body["error"]["code"].as_str().map(str::to_owned)),
            );
            self.forget_source(&work.id).await;
            return Ok(Err(code));
        }
        let submitted: Submitted = response.error_for_status()?.json().await?;
        ensure!(valid_uuid(&submitted.job_id), "Invalid image job ID");
        Ok(Ok(submitted.job_id))
    }

    async fn job(&self, job: &str) -> Result<Option<Job>> {
        let endpoint = self.base_url.join(&format!("v1/jobs/{job}"))?;
        let response = self
            .request(|client| client.get(endpoint.clone()).header("Prefer", "wait=2"))
            .await?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        Ok(Some(response.error_for_status()?.json().await?))
    }

    pub async fn delete(&self, object: &str) -> Result<()> {
        self.objects.delete(&self.objects.image_key(object)).await
    }
}

fn service_failure(code: Option<String>) -> String {
    code.filter(|value| {
        value.len() <= 80
            && !value.is_empty()
            && value
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
    })
    .unwrap_or_else(|| "image_conversion_failed".into())
}

#[derive(FromRow)]
struct Work {
    id: String,
    state: String,
    created_at: i64,
    job_id: Option<String>,
    object_id: Option<String>,
    failure: Option<String>,
    facts_captured: bool,
    max_blocks: Option<u32>,
    first_quality: Option<u8>,
}

async fn claim(db: &SqlitePool) -> Result<Option<Work>> {
    Ok(sqlx::query_as("UPDATE uploads SET next_at=unixepoch()+?
                       WHERE id=(SELECT id FROM uploads WHERE state IN ('queued','converting','deleting')
                                 AND next_at<=unixepoch() ORDER BY next_at, created_at, id LIMIT 1)
                       RETURNING id,state,created_at,job_id,object_id,failure,
                       EXISTS(SELECT 1 FROM source_facts WHERE photo_id=uploads.id) AS facts_captured,
                       (SELECT max_32px_blocks FROM upload_output_limits WHERE photo_id=uploads.id) AS max_blocks,
                       (SELECT first_quality FROM render_options WHERE photo_id=uploads.id) AS first_quality")
        .bind(WORK_LEASE_SECONDS).fetch_optional(db).await?)
}

async fn release(db: &SqlitePool, work: &Work, delay: i64) -> Result<()> {
    sqlx::query("UPDATE uploads SET next_at=unixepoch()+? WHERE id=? AND state=?")
        .bind(delay)
        .bind(&work.id)
        .bind(&work.state)
        .execute(db)
        .await?;
    Ok(())
}

async fn settle(db: &SqlitePool, work: &Work, state: &str, failure: Option<&str>) -> Result<()> {
    sqlx::query("UPDATE uploads SET state=?,failure=?,source=NULL WHERE id=? AND state=?")
        .bind(state)
        .bind(failure)
        .bind(&work.id)
        .bind(&work.state)
        .execute(db)
        .await?;
    Ok(())
}

async fn advance(db: &SqlitePool, images: &ImageService, work: Work) -> Result<()> {
    match work.state.as_str() {
        "queued" => {
            let elapsed: i64 = sqlx::query_scalar("SELECT unixepoch()-?")
                .bind(work.created_at)
                .fetch_one(db)
                .await?;
            // The converter retains idempotency records for 24 hours.
            if elapsed >= 23 * 3600 {
                return settle(
                    db,
                    &work,
                    "submission_unknown",
                    Some("submission_needs_reconciliation"),
                )
                .await;
            }
            // Older queued rows keep their original payload in uploads.source.
            let source: Vec<u8> = sqlx::query_scalar(
                "SELECT coalesce(s.bytes,u.source) FROM uploads u LEFT JOIN upload_sources s ON s.photo_id=u.id WHERE u.id=?"
            ).bind(&work.id).fetch_one(db).await?;
            let source = Bytes::from(source);
            if !work.facts_captured {
                let input = source.clone();
                let facts =
                    tokio::task::spawn_blocking(move || crate::metadata::extract(&input)).await?;
                crate::edits::capture(db, &work.id, facts).await?;
            }
            match images.submit(&work, source).await? {
                Ok(job) => {
                    sqlx::query("UPDATE uploads SET state='converting',job_id=?,source=NULL,next_at=unixepoch()
                                 WHERE id=? AND state='queued'")
                        .bind(job).bind(&work.id).execute(db).await?;
                }
                Err(code) => settle(db, &work, "failed", Some(&code)).await?,
            }
        }
        "converting" => {
            let job_id = work
                .job_id
                .as_deref()
                .context("Missing conversion job ID")?;
            let Some(job) = images.job(job_id).await? else {
                return settle(
                    db,
                    &work,
                    "submission_unknown",
                    Some("conversion_needs_reconciliation"),
                )
                .await;
            };
            match job.status.as_str() {
                "succeeded" => {
                    let result = job.result.context("Missing conversion result")?;
                    let object_id = derived_id("upload", &work.id);
                    match images
                        .keep(&result, &object_id, MAX_WEBP_BYTES as i64, i64::MAX)
                        .await?
                    {
                        Kept::Stored(image) => {
                            sqlx::query("UPDATE uploads SET state='pending_review',failure=NULL,object_id=?,bytes=?,width=?,height=?,next_at=unixepoch()
                                         WHERE id=? AND state='converting'")
                                .bind(image.object_id).bind(image.bytes)
                                .bind(image.width).bind(image.height).bind(&work.id).execute(db).await?;
                            crate::moderation::IMAGE_WAKE.notify_one();
                            crate::moderation::EDIT_WAKE.notify_one();
                        }
                        Kept::Invalid => {
                            settle(db, &work, "failed", Some("invalid_webp_result")).await?
                        }
                        Kept::Expired => {
                            settle(db, &work, "failed", Some("result_expired")).await?
                        }
                    }
                    images.forget_source(&work.id).await;
                }
                "failed" | "canceled" | "expired" => {
                    let code = service_failure(job.error.map(|error| error.code));
                    settle(db, &work, "failed", Some(&code)).await?;
                    images.forget_source(&work.id).await;
                }
                _ => release(db, &work, if job.poll_after_ms == Some(0) { 0 } else { 1 }).await?,
            }
        }
        "deleting" => {
            let derived: bool =
                sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM thumbnails WHERE photo_id=?)")
                    .bind(&work.id)
                    .fetch_one(db)
                    .await?;
            if derived {
                THUMB_WAKE.notify_one();
                return release(db, &work, 1).await;
            }
            if let Some(id) = &work.object_id {
                images.delete(id).await?;
            }
            images.forget_source(&work.id).await;
            let state = if work.failure.as_deref() == Some("invalid_webp_result") {
                "failed"
            } else {
                "deleted"
            };
            settle(db, &work, state, work.failure.as_deref()).await?;
        }
        _ => unreachable!("Only actionable states are claimed"),
    }
    Ok(())
}

pub async fn worker(db: SqlitePool, images: std::sync::Arc<ImageService>, limit: usize) {
    crate::workers::dispatch(
        "conversion",
        limit,
        &WAKE,
        || claim(&db),
        |work| {
            let db = &db;
            let images = &images;
            async move {
                let id = work.id.clone();
                let state = work.state.clone();
                if let Err(error) = advance(db, images, work).await {
                    tracing::warn!(%id, %state, %error, "Image operation will retry");
                    let busy = error
                        .downcast_ref::<reqwest::Error>()
                        .and_then(|e| e.status())
                        .is_some_and(|s| matches!(s.as_u16(), 429 | 503));
                    let delay = if busy { 1 } else { 10 };
                    if let Err(error) = sqlx::query(
                        "UPDATE uploads SET next_at=unixepoch()+? WHERE id=? AND state=?",
                    )
                    .bind(delay)
                    .bind(id)
                    .bind(state)
                    .execute(db)
                    .await
                    {
                        tracing::error!(%error, "Could not reschedule image operation");
                    }
                }
            }
        },
    )
    .await;
}
