use crate::{
    api::{ApiError, App, Result},
    auth,
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::Arc};

const TOURS: [&str; 4] = ["home", "dashboard", "photos", "albums"];
type Records = BTreeMap<String, String>;

async fn records(app: &App, owner: &str) -> Result<Json<Records>> {
    let mut state: Records = TOURS
        .iter()
        .map(|id| (id.to_string(), "pending".into()))
        .collect();
    let saved: Vec<(String, String)> =
        sqlx::query_as("SELECT tour,status FROM account_tours WHERE owner=?")
            .bind(owner)
            .fetch_all(&app.db)
            .await?;
    state.extend(saved);
    Ok(Json(state))
}

pub async fn list(State(app): State<Arc<App>>, headers: HeaderMap) -> Result<Json<Records>> {
    let owner = auth::owner(&app, &headers, false).await?;
    records(&app, &owner).await
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
pub enum Change {
    Reset,
    Set { id: String, status: String },
}

pub async fn update(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Json(change): Json<Change>,
) -> Result<Json<Records>> {
    let owner = auth::owner(&app, &headers, true).await?;
    match change {
        Change::Reset => {
            sqlx::query("DELETE FROM account_tours WHERE owner=?")
                .bind(&owner)
                .execute(&app.db)
                .await?;
        }
        Change::Set { id, status }
            if TOURS.contains(&id.as_str())
                && matches!(status.as_str(), "pending" | "completed" | "skipped") =>
        {
            sqlx::query("INSERT INTO account_tours(owner,tour,status) VALUES (?,?,?) ON CONFLICT(owner,tour) DO UPDATE SET status=excluded.status")
                .bind(&owner).bind(id).bind(status).execute(&app.db).await?;
        }
        Change::Set { .. } => {
            return Err(ApiError(StatusCode::UNPROCESSABLE_ENTITY, "invalid_tour"));
        }
    }
    records(&app, &owner).await
}
