use crate::{metadata::SourceFacts, store};
use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, SqlitePool, Transaction};

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<u8>,
}

impl Text {
    pub fn normalize(mut self) -> Option<Self> {
        self.title = self.title.trim().to_owned();
        self.description = self.description.trim().to_owned();
        let title_ok = !self.title.is_empty()
            && self.title.chars().count() <= 180
            && !self.title.chars().any(char::is_control);
        let description_ok = self.description.chars().count() <= 2000
            && !self
                .description
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'));
        if self.tags.len() > 20 || self.rating.is_some_and(|v| !(1..=5).contains(&v)) {
            return None;
        }
        let mut seen = std::collections::HashSet::new();
        for tag in &mut self.tags {
            *tag = tag.trim().to_owned();
            if tag.is_empty()
                || tag.len() > 64
                || tag.chars().any(char::is_control)
                || !seen.insert(tag.to_lowercase())
            {
                return None;
            }
        }
        (title_ok && description_ok).then_some(self)
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AlbumDraft {
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub public: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    #[serde(default)]
    pub photo_ids: Vec<String>,
}

impl AlbumDraft {
    pub fn normalize(mut self) -> Option<Self> {
        let content = Text {
            title: self.title,
            description: self.description,
            ..Text::default()
        }
        .normalize()?;
        self.slug = self.slug.filter(|value| !value.is_empty());
        if self.slug.as_deref().is_some_and(|slug| !valid_slug(slug)) {
            return None;
        }
        self.title = content.title;
        self.description = content.description;
        let mut seen = std::collections::HashSet::new();
        if self.photo_ids.len() > store::PHOTO_LIMIT as usize
            || self
                .photo_ids
                .iter()
                .any(|id| !store::valid_uuid(id) || !seen.insert(id))
        {
            return None;
        }
        Some(self)
    }
}

pub fn valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 80
        && !store::valid_uuid(slug)
        && !slug.bytes().all(|b| b.is_ascii_digit())
        && slug.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

#[derive(sqlx::FromRow)]
pub struct Projection {
    pub current: Option<String>,
    pub review_state: Option<String>,
    pub reason: Option<String>,
    pub published: Option<String>,
}

#[derive(Serialize)]
pub struct View<T> {
    pub published: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft: Option<T>,
    pub review_state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl Projection {
    pub fn owner<T: serde::de::DeserializeOwned>(self) -> anyhow::Result<View<T>> {
        Ok(View {
            published: decode(self.published)?,
            draft: decode(self.current)?,
            review_state: self.review_state.unwrap_or_else(|| "pending".into()),
            reason: self.reason,
        })
    }

    pub fn public<T: serde::de::DeserializeOwned>(self) -> anyhow::Result<View<T>> {
        Ok(View {
            published: decode(self.published)?,
            draft: None,
            review_state: "approved".into(),
            reason: None,
        })
    }
}

fn decode<T: serde::de::DeserializeOwned>(value: Option<String>) -> anyhow::Result<Option<T>> {
    Ok(value.as_deref().map(serde_json::from_str).transpose()?)
}

pub const EDIT_PROJECTION: &str = "
    latest.body AS current, latest.state AS review_state, latest.reason,
    approved.body AS published";
pub const PHOTO_EDITS: &str = "
    LEFT JOIN edits latest ON latest.seq=(SELECT max(seq) FROM edits WHERE target_type='photo' AND target_id=u.id)
    LEFT JOIN edits approved ON approved.seq=(SELECT max(seq) FROM edits WHERE target_type='photo' AND target_id=u.id AND state='approved')";
pub const ALBUM_EDITS: &str = "
    LEFT JOIN edits latest ON latest.seq=(SELECT max(seq) FROM edits WHERE target_type='album' AND target_id=a.id)
    LEFT JOIN edits approved ON approved.seq=(SELECT max(seq) FROM edits WHERE target_type='album' AND target_id=a.id AND state='approved')";

pub async fn replace(
    tx: &mut Transaction<'_, Sqlite>,
    kind: &str,
    id: &str,
    draft: &impl Serialize,
) -> anyhow::Result<String> {
    let body = serde_json::to_string(draft)?;
    let active: Option<(String, String, String)> = sqlx::query_as(
        "SELECT id,body,state FROM edits WHERE target_type=? AND target_id=? ORDER BY seq DESC LIMIT 1"
    ).bind(kind).bind(id).fetch_optional(&mut **tx).await?;
    if let Some((id, existing, state)) = active
        && existing == body
        && matches!(state.as_str(), "approved" | "pending")
    {
        return Ok(id);
    }
    sqlx::query(
        "DELETE FROM moderation_jobs WHERE kind='edit' AND target_id IN
                 (SELECT id FROM edits WHERE target_type=? AND target_id=? AND state='pending')",
    )
    .bind(kind)
    .bind(id)
    .execute(&mut **tx)
    .await?;
    sqlx::query("UPDATE edits SET state='superseded' WHERE target_type=? AND target_id=? AND state='pending'")
        .bind(kind).bind(id).execute(&mut **tx).await?;
    let edit = store::uuid();
    sqlx::query(
        "INSERT INTO edits(id,target_type,target_id,body,state) VALUES (?,?,?,?,'pending')",
    )
    .bind(&edit)
    .bind(kind)
    .bind(id)
    .bind(body)
    .execute(&mut **tx)
    .await?;
    Ok(edit)
}

pub async fn capture(db: &SqlitePool, photo: &str, facts: SourceFacts) -> anyhow::Result<()> {
    let body = serde_json::to_string(&facts)?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    sqlx::query("INSERT OR IGNORE INTO source_facts(photo_id,body) VALUES (?,?)")
        .bind(photo)
        .bind(body)
        .execute(&mut *tx)
        .await?;
    let has_edit: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM edits WHERE target_type='photo' AND target_id=?)",
    )
    .bind(photo)
    .fetch_one(&mut *tx)
    .await?;
    if !has_edit {
        let title: String = sqlx::query_scalar("SELECT name FROM uploads WHERE id=?")
            .bind(photo)
            .fetch_one(&mut *tx)
            .await?;
        let draft = Text {
            title,
            description: facts.embedded_description.unwrap_or_default(),
            ..Text::default()
        };
        replace(&mut tx, "photo", photo, &draft).await?;
    }
    tx.commit().await?;
    crate::moderation::EDIT_WAKE.notify_one();
    Ok(())
}
