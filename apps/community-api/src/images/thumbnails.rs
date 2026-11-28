use super::{ImageService, Submitted, THUMB_BYTES, THUMB_EDGE, THUMB_WAKE, WAKE};
use crate::store::{WORK_LEASE_SECONDS, uuid, valid_uuid};
use anyhow::{Context, Result, ensure};
use serde_json::json;
use sqlx::{FromRow, SqlitePool};
use std::sync::Arc;

#[derive(FromRow)]
struct Thumbnail {
    photo_id: String,
    request_key: String,
    owner: String,
    source: String,
    bytes: Option<i64>,
    state: String,
    parent_state: String,
    job_id: Option<String>,
    object_id: Option<String>,
    lease: String,
}

async fn claim(db: &SqlitePool) -> Result<Option<Thumbnail>> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let row: Option<(String,String)> = sqlx::query_as(
        "UPDATE thumbnails SET lease=?,next_at=unixepoch()+?
         WHERE photo_id=(SELECT t.photo_id FROM thumbnails t JOIN uploads u ON u.id=t.photo_id
          WHERE t.next_at<=unixepoch() AND (t.state NOT IN ('failed','ready') OR u.state IN ('deleting','deleted')
           OR (t.state='ready' AND u.state='approved' AND NOT EXISTS
               (SELECT 1 FROM thumbnail_hashes h WHERE h.photo_id=t.photo_id)))
          ORDER BY t.next_at,u.created_at LIMIT 1) RETURNING photo_id,lease"
    ).bind(uuid()).bind(WORK_LEASE_SECONDS).fetch_optional(&mut *tx).await?;
    let result = if let Some((photo, lease)) = row {
        sqlx::query_as("SELECT t.photo_id,t.request_key,u.owner,u.object_id AS source,t.bytes,
                        t.state,u.state AS parent_state,t.job_id,t.object_id,t.lease
                        FROM thumbnails t JOIN uploads u ON t.photo_id=u.id WHERE t.photo_id=? AND t.lease=?")
            .bind(photo).bind(lease).fetch_optional(&mut *tx).await?
    } else {
        None
    };
    tx.commit().await?;
    Ok(result)
}

async fn advance(db: &SqlitePool, service: &ImageService, work: &Thumbnail) -> Result<()> {
    let removing = matches!(work.parent_state.as_str(), "deleted" | "deleting");
    if removing
        && matches!(
            work.state.as_str(),
            "queued" | "ready" | "failed" | "discard"
        )
    {
        if let Some(object) = &work.object_id {
            service.delete(object).await?;
        }
        sqlx::query("DELETE FROM thumbnails WHERE photo_id=? AND lease=?")
            .bind(&work.photo_id)
            .bind(&work.lease)
            .execute(db)
            .await?;
        WAKE.notify_one();
        return Ok(());
    }
    if work.state == "ready" {
        let object = work
            .object_id
            .as_deref()
            .context("Missing thumbnail object")?;
        let size = work
            .bytes
            .filter(|n| (1..=THUMB_BYTES).contains(n))
            .context("Invalid thumbnail length")?;
        let webp = service.content(object, size as u64).await?.bytes().await?;
        let hash = tokio::task::spawn_blocking(move || -> Result<Vec<u8>> {
            let mut image = image::ImageReader::with_format(
                std::io::Cursor::new(webp),
                image::ImageFormat::WebP,
            );
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(THUMB_EDGE as u32);
            limits.max_image_height = Some(THUMB_EDGE as u32);
            image.limits(limits);
            let rgba = image.decode()?.thumbnail(100, 100).to_rgba8();
            Ok(thumbhash::rgba_to_thumb_hash(
                rgba.width() as usize,
                rgba.height() as usize,
                rgba.as_raw(),
            ))
        })
        .await??;
        let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::query("INSERT OR IGNORE INTO thumbnail_hashes(photo_id,hash)
                     SELECT photo_id,? FROM thumbnails WHERE photo_id=? AND lease=? AND state='ready' AND object_id=?")
            .bind(hash).bind(&work.photo_id).bind(&work.lease).bind(object).execute(&mut *tx).await?;
        sqlx::query("UPDATE thumbnails SET lease=NULL,next_at=0 WHERE photo_id=? AND lease=?")
            .bind(&work.photo_id)
            .bind(&work.lease)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(());
    }
    let (state, job, object, bytes, delay) = match work.state.as_str() {
        "queued" | "submitting" => {
            // Persist intent before sending. A deleting parent stays available while a submission is uncertain.
            let changed = sqlx::query(
                "UPDATE thumbnails SET state='submitting' WHERE photo_id=? AND lease=?",
            )
            .bind(&work.photo_id)
            .bind(&work.lease)
            .execute(db)
            .await?;
            if changed.rows_affected() == 0 {
                return Ok(());
            }
            let endpoint = service.base_url.join("v1/jobs")?;
            let options = json!({"format":"webp","source_object_id":work.source,
                "compression":{"max_edge":THUMB_EDGE,"first_quality":78,"max_bytes":THUMB_BYTES},
                "destination":{"type":"object","visibility":"private","quota_account_id":work.owner}});
            let response = service
                .request(|client| {
                    client
                        .post(endpoint.clone())
                        .header("Idempotency-Key", &work.request_key)
                        .json(&options)
                })
                .await?;
            if matches!(
                response.status().as_u16(),
                400 | 404 | 409 | 413 | 415 | 422
            ) {
                // Admission limits in this service are 429 or 507 and remain retryable.
                ("failed", None, None, None, 0)
            } else {
                let submitted: Submitted = response.error_for_status()?.json().await?;
                ensure!(valid_uuid(&submitted.job_id), "Invalid thumbnail job ID");
                ("converting", Some(submitted.job_id), None, None, 0)
            }
        }
        "converting" => {
            let id = work.job_id.as_deref().context("Missing thumbnail job")?;
            match service.job(id).await? {
                Some(job) if job.status == "succeeded" => {
                    let result = job.result.context("Missing thumbnail result")?;
                    ensure!(
                        result.kind == "object" && valid_uuid(&result.object_id),
                        "Invalid thumbnail result"
                    );
                    let image = service.metadata(&result.object_id).await?;
                    let valid = image.object_id == result.object_id
                        && image.format == "webp"
                        && image.content_type == "image/webp"
                        && image.visibility == "private"
                        && (1..=THUMB_BYTES).contains(&image.bytes)
                        && (1..=THUMB_EDGE).contains(&image.width)
                        && (1..=THUMB_EDGE).contains(&image.height);
                    (
                        if valid { "ready" } else { "discard" },
                        None,
                        Some(result.object_id),
                        Some(image.bytes),
                        0,
                    )
                }
                Some(job) if !matches!(job.status.as_str(), "failed" | "canceled" | "expired") => {
                    ("converting", work.job_id.clone(), None, None, 1)
                }
                _ => ("failed", None, None, None, 0),
            }
        }
        "discard" => {
            service
                .delete(
                    work.object_id
                        .as_deref()
                        .context("Missing thumbnail object")?,
                )
                .await?;
            ("failed", None, None, None, 0)
        }
        _ => return Ok(()),
    };
    sqlx::query("UPDATE thumbnails SET state=?,job_id=?,object_id=?,bytes=?,next_at=unixepoch()+?,lease=NULL
                 WHERE photo_id=? AND lease=?")
        .bind(state).bind(job).bind(object).bind(bytes).bind(delay).bind(&work.photo_id).bind(&work.lease)
        .execute(db).await?;
    Ok(())
}

pub async fn thumbnail_worker(db: SqlitePool, service: Arc<ImageService>, limit: usize) {
    crate::workers::dispatch("thumbnail",limit,&THUMB_WAKE,||claim(&db),|row| {
        let db=&db; let service=&service;
        async move {
            if let Err(error)=advance(db,service,&row).await {
                tracing::warn!(%error,"Thumbnail operation will retry");
                if let Err(error)=sqlx::query("UPDATE thumbnails SET lease=NULL,next_at=unixepoch()+5 WHERE photo_id=? AND lease=?")
                    .bind(&row.photo_id).bind(&row.lease).execute(db).await {
                    tracing::error!(%error,"Could not reschedule thumbnail");
                }
            }
        }
    }).await;
}
