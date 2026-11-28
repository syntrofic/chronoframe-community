use anyhow::{Result, ensure};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{
    Row, SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};
use std::{path::Path, time::Duration};
use uuid::Uuid;

pub const PHOTO_LIMIT: i64 = 2666;
pub const MAX_WEBP_BYTES: usize = 2_800_000;
pub const MAX_INPUT_BYTES: usize = 20_000_000;
pub const REVIEW_SECONDS: i64 = 300;
pub const WORK_LEASE_SECONDS: i64 = 120;
pub const RESERVED: &str = "state IN ('queued','converting','pending_review','approved','rejected','deleting','submission_unknown')";

pub async fn open(path: &Path) -> Result<SqlitePool> {
    if let Some(parent) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Full)
        .busy_timeout(Duration::from_secs(5))
        .pragma("secure_delete", "ON");
    let db = SqlitePoolOptions::new()
        .max_connections(8)
        .connect_with(options)
        .await?;
    sqlx::raw_sql(include_str!("schema.sql"))
        .execute(&db)
        .await?;
    sqlx::query(
        "INSERT OR IGNORE INTO account_names(owner,username)
         SELECT id, 'member-' || replace(id,'-','') FROM accounts
         WHERE NOT EXISTS(SELECT 1 FROM account_names WHERE owner=accounts.id)",
    )
    .execute(&db)
    .await?;
    let profiles_migrated: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE name='20261128_account_profiles')",
    )
    .fetch_one(&db)
    .await?;
    if !profiles_migrated {
        let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::query(
            "INSERT OR IGNORE INTO account_profiles(owner,initialized_at)
             SELECT id,unixepoch() FROM accounts",
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO profile_revisions(id,owner,body,state)
             SELECT lower(hex(randomblob(16))),n.owner,
                    json_object('displayName',n.username,'author','','slogan','','homeView','photos','theme','system'),
                    'approved'
             FROM account_names n
             WHERE NOT EXISTS(SELECT 1 FROM profile_revisions r WHERE r.owner=n.owner)",
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query("INSERT INTO schema_migrations(name) VALUES ('20261128_account_profiles')")
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
    }
    sqlx::query(
        "INSERT INTO edits(id,target_type,target_id,body,state)
         SELECT lower(hex(randomblob(16))), 'photo', u.id,
                json_object('title',u.name,'description',''), 'pending'
         FROM uploads u WHERE u.state IN ('converting','pending_review','approved','rejected')
         AND NOT EXISTS(SELECT 1 FROM edits WHERE target_type='photo' AND target_id=u.id)",
    )
    .execute(&db)
    .await?;
    sqlx::query(
        "DELETE FROM moderation_jobs WHERE
         (kind='image' AND NOT EXISTS(SELECT 1 FROM uploads WHERE id=moderation_jobs.target_id AND state='pending_review'))
         OR (kind='edit'
           AND NOT EXISTS(SELECT 1 FROM edits WHERE id=moderation_jobs.target_id AND state='pending')
           AND NOT EXISTS(SELECT 1 FROM profile_revisions WHERE id=moderation_jobs.target_id AND state='pending'))"
    ).execute(&db).await?;
    Ok(db)
}

pub fn uuid() -> String {
    Uuid::new_v4().to_string()
}

pub fn valid_uuid(value: &str) -> bool {
    Uuid::parse_str(value).is_ok_and(|id| id.to_string() == value)
}

pub fn digest(value: &[u8]) -> String {
    format!("{:x}", Sha256::digest(value))
}

pub fn canonical_username(value: &str) -> Option<String> {
    let name = value.to_ascii_lowercase();
    let bytes = name.as_bytes();
    if !(1..=48).contains(&bytes.len())
        || !bytes[0].is_ascii_alphanumeric()
        || !bytes[bytes.len() - 1].is_ascii_alphanumeric()
        || !bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        || valid_uuid(&name)
        || matches!(
            name.as_str(),
            "api"
                | "u"
                | "manage"
                | "community-api"
                | "internal"
                | "dashboard"
                | "onboarding"
                | "signin"
                | "assets"
                | "photos"
                | "albums"
                | "globe"
        )
    {
        return None;
    }
    Some(name)
}

pub async fn claim_username(
    db: &mut sqlx::SqliteConnection,
    owner: &str,
    preferred: Option<&str>,
) -> Result<String, sqlx::Error> {
    let fallback = format!("member-{}", owner.replace('-', ""));
    let preferred = preferred
        .and_then(canonical_username)
        .filter(|name| !name.starts_with("member-"))
        .unwrap_or_else(|| fallback.clone());
    sqlx::query("INSERT OR IGNORE INTO account_names(owner,username) VALUES (?,?), (?,?)")
        .bind(owner)
        .bind(preferred)
        .bind(owner)
        .bind(fallback)
        .execute(&mut *db)
        .await?;
    sqlx::query_scalar("SELECT username FROM account_names WHERE owner=?")
        .bind(owner)
        .fetch_one(&mut *db)
        .await
}

pub async fn account_id(db: &SqlitePool, username: &str) -> Result<Option<String>, sqlx::Error> {
    let Some(username) = canonical_username(username) else {
        return Ok(None);
    };
    sqlx::query_scalar("SELECT owner FROM account_names WHERE username=?")
        .bind(username)
        .fetch_optional(db)
        .await
}

pub async fn account_name(db: &SqlitePool, owner: &str) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT username FROM account_names WHERE owner=?")
        .bind(owner)
        .fetch_optional(db)
        .await
}

pub async fn issue_session(
    db: &SqlitePool,
    issuer: &str,
    subject: &str,
    preferred_username: Option<&str>,
    lifetime: i64,
) -> Result<(String, String)> {
    ensure!(
        !subject.trim().is_empty() && subject.len() <= 256,
        "Invalid identity subject"
    );
    let mut tx = db.begin().await?;
    let owner: String = sqlx::query_scalar(
        "INSERT INTO accounts(id,issuer,subject) VALUES (?,?,?)
         ON CONFLICT(issuer,subject) DO UPDATE SET subject=excluded.subject RETURNING id",
    )
    .bind(uuid())
    .bind(issuer)
    .bind(subject)
    .fetch_one(&mut *tx)
    .await?;
    let username = claim_username(&mut tx, &owner, preferred_username).await?;
    sqlx::query("DELETE FROM sessions WHERE expires_at<=unixepoch()")
        .execute(&mut *tx)
        .await?;
    let token = format!("{}.{}", uuid(), uuid());
    sqlx::query("INSERT INTO sessions(digest,owner,expires_at) VALUES (?,?,unixepoch()+?)")
        .bind(digest(token.as_bytes()))
        .bind(owner)
        .bind(lifetime)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((token, username))
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Photo {
    pub id: String,
    pub name: String,
    pub state: String,
    pub bytes: Option<i64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub failure: Option<String>,
    pub review_reason: Option<String>,
}

pub const PHOTO_FIELDS: &str = "id,name,state,bytes,width,height,failure,review_reason";

pub async fn photo(db: &SqlitePool, owner: &str, id: &str) -> Result<Option<Photo>, sqlx::Error> {
    sqlx::query_as(&format!(
        "SELECT {PHOTO_FIELDS} FROM uploads WHERE owner=? AND id=? AND state!='deleted'"
    ))
    .bind(owner)
    .bind(id)
    .fetch_optional(db)
    .await
}

pub enum Reserve {
    Accepted(String),
    KeyConflict,
    Full,
    Busy,
}

pub async fn reserve(
    db: &SqlitePool,
    owner: &str,
    key: &str,
    name: &str,
    bytes: &[u8],
    max_blocks: Option<u32>,
) -> Result<Reserve, sqlx::Error> {
    let checksum = digest(bytes);
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let previous =
        sqlx::query("SELECT id,checksum,name FROM uploads WHERE owner=? AND request_key=?")
            .bind(owner)
            .bind(key)
            .fetch_optional(&mut *tx)
            .await?;
    if let Some(row) = previous {
        return Ok(
            if row.get::<String, _>("checksum") == checksum && row.get::<String, _>("name") == name
            {
                Reserve::Accepted(row.get("id"))
            } else {
                Reserve::KeyConflict
            },
        );
    }
    let used: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM uploads WHERE owner=? AND {RESERVED}"
    ))
    .bind(owner)
    .fetch_one(&mut *tx)
    .await?;
    if used >= PHOTO_LIMIT {
        return Ok(Reserve::Full);
    }
    let queued: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM uploads WHERE state='queued'")
        .fetch_one(&mut *tx)
        .await?;
    if queued >= 192 {
        return Ok(Reserve::Busy);
    }
    let id = uuid();
    sqlx::query(
        "INSERT INTO uploads(id, owner, request_key, name, checksum, state)
                 VALUES (?, ?, ?, ?, ?, 'queued')",
    )
    .bind(&id)
    .bind(owner)
    .bind(key)
    .bind(name)
    .bind(checksum)
    .execute(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO upload_sources(photo_id,bytes) VALUES (?,?)")
        .bind(&id)
        .bind(bytes)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO render_options(photo_id,first_quality) VALUES (?,84)")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    if let Some(limit) = max_blocks {
        sqlx::query("INSERT INTO upload_output_limits (photo_id,max_32px_blocks) VALUES (?,?)")
            .bind(&id)
            .bind(limit)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Reserve::Accepted(id))
}
