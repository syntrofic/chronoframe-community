use crate::{
    api::{self, Decision, ReviewClaim, ReviewResult},
    catalog::{self, EditClaim},
    images::ImageService,
    metadata::SourceFacts,
    store,
};
use anyhow::{Result, bail, ensure};
use reqwest::{Client, Response, StatusCode, Url, header};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use std::{env, sync::Arc, time::Duration};

pub static IMAGE_WAKE: tokio::sync::Notify = tokio::sync::Notify::const_new();
pub static EDIT_WAKE: tokio::sync::Notify = tokio::sync::Notify::const_new();

pub const IMAGE_BLOCK_LIMIT: u32 = 10_000;

pub struct Moderator {
    base: Url,
    client: Client,
    token: String,
}

#[derive(Deserialize)]
struct Submitted {
    id: String,
}

enum Update {
    Poll { remote: String, delay: i64 },
    Retry { delay: i64 },
    Blocked(&'static str),
    Complete(Decision),
}

impl Moderator {
    pub fn load() -> Result<Option<Self>> {
        let token = match env::var("MODERATION_API_TOKEN") {
            Ok(token) if !token.is_empty() => token,
            Ok(_) | Err(env::VarError::NotPresent) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        ensure!(
            token.len() <= 512 && token.bytes().all(|value| value.is_ascii_graphic()),
            "Invalid moderation service credential"
        );
        let base = Url::parse(
            &env::var("MODERATION_SERVICE_URL").unwrap_or_else(|_| "http://127.0.0.1:18181".into()),
        )?;
        ensure!(
            matches!(base.scheme(), "http" | "https")
                && base.host().is_some()
                && base.path() == "/"
                && base.username().is_empty()
                && base.password().is_none()
                && base.query().is_none()
                && base.fragment().is_none(),
            "MODERATION_SERVICE_URL must be an HTTP(S) origin"
        );
        Ok(Some(Self {
            base,
            token,
            client: Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(25))
                .build()?,
        }))
    }

    pub async fn moderate_webp(&self, data: Vec<u8>) -> Result<Decision> {
        let response = self
            .client
            .post(self.base.join("v1/jobs")?)
            .header("Prefer", "wait=2")
            .header(header::CONTENT_TYPE, "image/webp")
            .bearer_auth(&self.token)
            .body(data)
            .send()
            .await?;
        ensure!(
            response.status() == StatusCode::ACCEPTED,
            "Avatar moderation submission returned {}",
            response.status()
        );
        let submitted: Submitted = response.json().await?;
        ensure!(
            store::valid_uuid(&submitted.id),
            "Invalid moderation job ID"
        );
        for _ in 0..75 {
            match self.poll(&submitted.id).await? {
                Update::Complete(decision) => return Ok(decision),
                Update::Poll { delay, .. } | Update::Retry { delay } => {
                    tokio::time::sleep(Duration::from_secs(delay as u64)).await;
                }
                Update::Blocked(reason) => bail!(reason),
            }
        }
        bail!("Avatar moderation timed out")
    }

    async fn submit(&self, db: &SqlitePool, images: &ImageService, job: &Job) -> Result<Update> {
        let request = self
            .client
            .post(self.base.join("v1/jobs")?)
            .header("Prefer", "wait=2")
            .bearer_auth(&self.token);
        let request = match job {
            Job::Image(photo) => {
                let blocks = photo.width.div_euclid(32) + i64::from(photo.width % 32 != 0);
                let rows = photo.height.div_euclid(32) + i64::from(photo.height % 32 != 0);
                if blocks.saturating_mul(rows) > i64::from(IMAGE_BLOCK_LIMIT) {
                    return Ok(Update::Blocked(
                        "这张照片的成品尺寸超出审核限制，请重新上传。",
                    ));
                }
                let data = images
                    .content(&photo.object_id, photo.bytes as u64)
                    .await?
                    .bytes()
                    .await?;
                request
                    .header(header::CONTENT_TYPE, "image/webp")
                    .body(data)
            }
            Job::Edit(edit) => {
                let text = review_text(db, edit).await?;
                request.json(&json!({"text":text}))
            }
        };
        let response = request.send().await?;
        match response.status() {
            StatusCode::ACCEPTED => {
                let wait = status_delay(&response);
                let submitted: Submitted = response.json().await?;
                ensure!(
                    store::valid_uuid(&submitted.id),
                    "Invalid moderation job ID"
                );
                Ok(Update::Poll {
                    remote: submitted.id,
                    delay: wait,
                })
            }
            StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE => Ok(Update::Retry {
                delay: retry_after(&response),
            }),
            StatusCode::BAD_REQUEST
            | StatusCode::PAYLOAD_TOO_LARGE
            | StatusCode::UNSUPPORTED_MEDIA_TYPE => Ok(Update::Blocked(
                "审核服务无法读取此内容，请检查后重新提交。",
            )),
            status => bail!("Moderation submission returned {status}"),
        }
    }

    async fn poll(&self, id: &str) -> Result<Update> {
        ensure!(store::valid_uuid(id), "Invalid stored moderation job ID");
        let response = self
            .client
            .get(self.base.join(&format!("v1/jobs/{id}"))?)
            .header("Prefer", "wait=2")
            .bearer_auth(&self.token)
            .send()
            .await?;
        match response.status() {
            StatusCode::ACCEPTED
            | StatusCode::TOO_MANY_REQUESTS
            | StatusCode::SERVICE_UNAVAILABLE => Ok(Update::Poll {
                remote: id.to_owned(),
                delay: if response.status() == StatusCode::ACCEPTED {
                    status_delay(&response)
                } else {
                    retry_after(&response)
                },
            }),
            StatusCode::NOT_FOUND => Ok(Update::Retry { delay: 5 }),
            StatusCode::BAD_GATEWAY => Ok(Update::Retry { delay: 30 }),
            StatusCode::OK => {
                let decision = match response.text().await?.trim() {
                    "合格" => Decision::Approved,
                    "不合格" => Decision::Rejected,
                    _ => bail!("Moderation returned an unknown verdict"),
                };
                Ok(Update::Complete(decision))
            }
            status => bail!("Moderation polling returned {status}"),
        }
    }
}

fn status_delay(response: &Response) -> i64 {
    if response
        .headers()
        .get(header::RETRY_AFTER)
        .is_some_and(|value| value == "0")
    {
        0
    } else {
        retry_after(response)
    }
}

fn retry_after(response: &Response) -> i64 {
    response
        .headers()
        .get(header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok()?.parse::<i64>().ok())
        .unwrap_or(1)
        .clamp(1, 60)
}

async fn review_text(db: &SqlitePool, edit: &EditClaim) -> Result<String> {
    let draft: Value = serde_json::from_str(&edit.body)?;
    let mut value = if edit.target_type == "profile" {
        json!({
            "display_name":draft["displayName"],
            "author":draft["author"],
            "slogan":draft["slogan"],
        })
    } else {
        json!({"title":draft["title"],"description":draft["description"]})
    };
    if edit.target_type != "profile" {
        for field in ["tags", "rating", "slug"] {
            if let Some(content) = draft.get(field) {
                value[field] = content.clone();
            }
        }
    }
    if edit.target_type == "photo" {
        let raw: Option<String> =
            sqlx::query_scalar("SELECT body FROM source_facts WHERE photo_id=?")
                .bind(&edit.target_id)
                .fetch_optional(db)
                .await?;
        if let Some(raw) = raw {
            let mut facts: SourceFacts = serde_json::from_str(&raw)?;
            facts.prepare_display();
            value["photo_metadata"] = json!({
                "camera":facts.camera, "camera_make":facts.camera_make, "camera_model":facts.camera_model,
                "lens_make":facts.lens_make, "lens":facts.lens, "captured_at":facts.captured_at
            });
        }
    }
    let result = serde_json::to_string(&value)?;
    ensure!(
        result.len() <= 16_000,
        "Moderation text exceeds the service limit"
    );
    Ok(result)
}

#[derive(Clone, Copy)]
pub enum Kind {
    Image,
    Edit,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Edit => "edit",
        }
    }
}

enum Job {
    Image(ReviewClaim),
    Edit(EditClaim),
}

impl Job {
    fn id(&self) -> &str {
        match self {
            Self::Image(job) => &job.id,
            Self::Edit(job) => &job.id,
        }
    }

    fn lease(&self) -> &str {
        match self {
            Self::Image(job) => &job.lease,
            Self::Edit(job) => &job.lease,
        }
    }

    fn kind(&self) -> Kind {
        match self {
            Self::Image(_) => Kind::Image,
            Self::Edit(_) => Kind::Edit,
        }
    }
}

async fn release(
    db: &SqlitePool,
    job: &Job,
    delay: i64,
    remote: Option<&str>,
    blocked: Option<&str>,
) -> Result<()> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let sql = match job {
        Job::Image(_) => "UPDATE uploads SET review_lease=NULL,review_until=unixepoch()+?,
            review_reason=coalesce(?,review_reason) WHERE id=? AND review_lease=? AND state='pending_review'",
        Job::Edit(edit) if edit.target_type == "profile" => {
            "UPDATE profile_revisions SET review_lease=NULL,review_until=unixepoch()+?,
            reason=coalesce(?,reason) WHERE id=? AND review_lease=? AND state='pending'"
        }
        Job::Edit(_) => "UPDATE edits SET review_lease=NULL,review_until=unixepoch()+?,
            reason=coalesce(?,reason) WHERE id=? AND review_lease=? AND state='pending'",
    };
    let saved = sqlx::query(sql)
        .bind(delay)
        .bind(blocked)
        .bind(job.id())
        .bind(job.lease())
        .execute(&mut *tx)
        .await?;
    if saved.rows_affected() > 0 {
        sqlx::query(
            "INSERT INTO moderation_jobs(kind,target_id,remote_id,blocked) VALUES (?,?,?,?)
             ON CONFLICT(kind,target_id) DO UPDATE SET remote_id=excluded.remote_id,blocked=excluded.blocked"
        ).bind(job.kind().name()).bind(job.id()).bind(remote).bind(blocked.is_some())
            .execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn claim(db: &SqlitePool, kind: Kind) -> api::Result<Option<Job>> {
    match kind {
        Kind::Image => Ok(api::claim_image(db, true, true).await?.map(Job::Image)),
        Kind::Edit => {
            if let Some(edit) = catalog::claim_edit(db, true, true).await? {
                Ok(Some(Job::Edit(edit)))
            } else {
                Ok(crate::profile::claim_profile(db, true, true)
                    .await?
                    .map(Job::Edit))
            }
        }
    }
}

async fn step(
    db: &SqlitePool,
    service: &Moderator,
    images: &ImageService,
    job: &Job,
) -> Result<()> {
    let remote: Option<String> = sqlx::query_scalar::<_, Option<String>>(
        "SELECT remote_id FROM moderation_jobs WHERE kind=? AND target_id=?",
    )
    .bind(job.kind().name())
    .bind(job.id())
    .fetch_optional(db)
    .await?
    .flatten();
    let update = match remote.as_deref() {
        Some(id) => service.poll(id).await,
        None => service.submit(db, images, job).await,
    };
    match update {
        Ok(Update::Poll { remote, delay }) => release(db, job, delay, Some(&remote), None).await?,
        Ok(Update::Retry { delay }) => release(db, job, delay, None, None).await?,
        Ok(Update::Blocked(reason)) => release(db, job, 0, None, Some(reason)).await?,
        Ok(Update::Complete(decision)) => {
            let reason =
                matches!(decision, Decision::Rejected).then(|| "内容审核未通过。".to_owned());
            let result = ReviewResult { decision, reason };
            let completed = match job {
                Job::Image(_) => api::complete_image(db, job.id(), job.lease(), &result).await,
                Job::Edit(edit) if edit.target_type == "profile" => {
                    crate::profile::complete_profile(db, job.id(), job.lease(), &result).await
                }
                Job::Edit(_) => catalog::complete_edit(db, job.id(), job.lease(), &result).await,
            };
            if let Err(error) = completed
                && error.0 != StatusCode::CONFLICT
            {
                bail!("Could not apply moderation decision: {error:?}");
            }
        }
        Err(error) => {
            tracing::warn!(id=job.id(), kind=job.kind().name(), %error, "Moderation will retry");
            release(db, job, 15, remote.as_deref(), None).await?;
        }
    }
    Ok(())
}

pub async fn worker(
    db: SqlitePool,
    service: Arc<Moderator>,
    images: Arc<ImageService>,
    kind: Kind,
    limit: usize,
) {
    let wake = match kind {
        Kind::Image => &IMAGE_WAKE,
        Kind::Edit => &EDIT_WAKE,
    };
    crate::workers::dispatch(
        kind.name(),
        limit,
        wake,
        || claim(&db, kind),
        |job| {
            let db = &db;
            let service = &service;
            let images = &images;
            async move {
                if let Err(error) = step(db, service, images, &job).await {
                    tracing::error!(kind=kind.name(),%error,"Moderation job could not advance");
                }
            }
        },
    )
    .await;
}
