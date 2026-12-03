mod api;
mod auth;
mod catalog;
mod edits;
mod images;
mod metadata;
mod moderation;
mod objects;
mod profile;
mod store;
mod tours;
mod workers;

use anyhow::{Context, Result, bail, ensure};
use std::{env, path::PathBuf, sync::Arc};
use tokio::sync::Semaphore;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt().with_target(false).init();
    let arguments: Vec<_> = env::args().skip(1).collect();
    let allow_dev_sessions = env::var("CHRONOFRAME_ALLOW_DEV_SESSIONS").as_deref() == Ok("true");
    let db_file = PathBuf::from(
        env::var_os("CHRONOFRAME_DATABASE").unwrap_or_else(|| "data/community.sqlite".into()),
    );
    if let [command, subject] = arguments.as_slice()
        && command == "issue-dev-session"
    {
        ensure!(
            allow_dev_sessions,
            "Set CHRONOFRAME_ALLOW_DEV_SESSIONS=true to issue a development session"
        );
        let db = store::open(&db_file).await?;
        println!(
            "{}",
            store::issue_session(&db, "local-dev", subject, Some(subject), 3600)
                .await?
                .0
        );
        return Ok(());
    }
    if arguments.as_slice() == ["backfill-thumbnails"] {
        let db = store::open(&db_file).await?;
        let count = sqlx::query("INSERT OR IGNORE INTO thumbnails(photo_id,request_key)
            SELECT id,lower(hex(randomblob(16))) FROM uploads WHERE state='approved' AND object_id IS NOT NULL")
            .execute(&db).await?.rows_affected();
        println!("Queued {count} existing photos for thumbnails");
        return Ok(());
    }
    if !arguments.is_empty() {
        bail!(
            "Usage: chronoframe-community-api [issue-dev-session <account> | backfill-thumbnails]"
        );
    }
    let endpoint =
        env::var("IMAGE_SERVICE_URL").unwrap_or_else(|_| "http://127.0.0.1:18180".into());
    let images = Arc::new(images::ImageService::new(
        &endpoint,
        env::var("IMAGE_SERVICE_NAME").context("Set IMAGE_SERVICE_NAME")?,
        env::var("IMAGE_SERVICE_PASSWORD").context("Set IMAGE_SERVICE_PASSWORD")?,
        objects::Objects::load()?,
    )?);
    let review_digest = match env::var("CHRONOFRAME_REVIEW_TOKEN") {
        Ok(token)
            if token.len() >= 32
                && token.len() <= 512
                && token.bytes().all(|byte| byte.is_ascii_graphic()) =>
        {
            Some(store::digest(token.as_bytes()))
        }
        Ok(_) => {
            bail!("CHRONOFRAME_REVIEW_TOKEN must be 32 to 512 non-whitespace ASCII characters")
        }
        Err(env::VarError::NotPresent) => None,
        Err(error) => return Err(error.into()),
    };
    let listen = env::var("CHRONOFRAME_LISTEN").unwrap_or_else(|_| "127.0.0.1:18330".into());
    let socket = tokio::net::TcpListener::bind(&listen).await?;
    let db = store::open(&db_file).await?;
    let moderator = moderation::Moderator::load()?.map(Arc::new);
    let conversion = workers::capacity("CHRONOFRAME_CONVERSION_CONCURRENCY", 48)?;
    let reviews = workers::capacity("CHRONOFRAME_REVIEW_CONCURRENCY", 48)?;
    let previews = workers::capacity("CHRONOFRAME_THUMBNAIL_CONCURRENCY", 8)?;
    let app = Arc::new(api::App {
        db: db.clone(),
        images: Arc::clone(&images),
        allow_dev_sessions,
        review_digest,
        moderation_enabled: moderator.is_some(),
        moderator: moderator.clone(),
        casdoor: auth::Casdoor::load()?,
        upload_slots: Semaphore::new(workers::capacity("CHRONOFRAME_UPLOAD_CONCURRENCY", 48)?),
        read_slots: Arc::new(Semaphore::new(64)),
    });
    tokio::spawn(images::worker(db.clone(), Arc::clone(&images), conversion));
    tokio::spawn(images::thumbnail_worker(
        db.clone(),
        Arc::clone(&images),
        previews,
    ));
    if let Some(moderator) = moderator {
        for kind in [moderation::Kind::Image, moderation::Kind::Edit] {
            tokio::spawn(moderation::worker(
                db.clone(),
                Arc::clone(&moderator),
                Arc::clone(&images),
                kind,
                reviews,
            ));
        }
    }
    tracing::info!(address=%socket.local_addr()?, "Community gallery API ready");
    axum::serve(socket, api::router(app))
        .with_graceful_shutdown(shutdown())
        .await?;
    Ok(())
}

async fn shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut terminate) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {},
                _ = terminate.recv() => {},
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
