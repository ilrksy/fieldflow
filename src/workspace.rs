use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

type ApiError = (StatusCode, &'static str);
const INVALID: ApiError = (
    StatusCode::BAD_REQUEST,
    "Check the required fields and their lengths.",
);
const UNAUTHORIZED: ApiError = (
    StatusCode::UNAUTHORIZED,
    "A valid workspace key is required.",
);
const MISSING: ApiError = (StatusCode::NOT_FOUND, "Record not found.");
const INTERNAL: ApiError = (
    StatusCode::INTERNAL_SERVER_ERROR,
    "Workspace service unavailable.",
);

#[derive(Clone)]
pub struct Store(Arc<Mutex<Connection>>);

impl Store {
    pub fn open() -> io::Result<Self> {
        let path = PathBuf::from(
            std::env::var("FIELD_FLOW_DB").unwrap_or_else(|_| "data/fieldflow.sqlite3".into()),
        );
        if let Some(parent) = path.parent().filter(|path| !path.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path).map_err(io::Error::other)?;
        conn.busy_timeout(Duration::from_secs(5))
            .map_err(io::Error::other)?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS workspaces (
                id INTEGER PRIMARY KEY, name TEXT NOT NULL, key_hash BLOB UNIQUE NOT NULL
             );
             CREATE TABLE IF NOT EXISTS projects (
                id INTEGER PRIMARY KEY, workspace INTEGER NOT NULL REFERENCES workspaces(id), name TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS reports (
                id INTEGER PRIMARY KEY, project INTEGER NOT NULL REFERENCES projects(id),
                work TEXT NOT NULL, variations TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'Draft' CHECK (status IN ('Draft', 'Reviewed', 'Submitted')),
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
             );
             CREATE INDEX IF NOT EXISTS projects_workspace ON projects(workspace);
             CREATE INDEX IF NOT EXISTS reports_project ON reports(project);"
        ).map_err(io::Error::other)?;
        Ok(Self(Arc::new(Mutex::new(conn))))
    }

    pub fn create_workspace(&self, name: &str) -> io::Result<String> {
        let name = check(name, 120)
            .map_err(|_| io::Error::other("Workspace name is required, max 120 characters"))?;
        let mut random = [0_u8; 32];
        getrandom::getrandom(&mut random).map_err(|e| io::Error::other(e.to_string()))?;
        let key: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
        let hash = Sha256::digest(key.as_bytes());
        self.0
            .lock()
            .map_err(|_| io::Error::other("Database unavailable"))?
            .execute(
                "INSERT INTO workspaces(name,key_hash) VALUES (?1,?2)",
                params![name, &hash[..]],
            )
            .map_err(io::Error::other)?;
        Ok(key)
    }

    async fn access<T: Send + 'static>(
        self,
        headers: HeaderMap,
        action: impl FnOnce(&Connection, i64, String) -> Result<T, ApiError> + Send + 'static,
    ) -> Result<T, ApiError> {
        let key = headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .filter(|key| key.len() == 64 && key.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .ok_or(UNAUTHORIZED)?;
        let hash = Sha256::digest(key.as_bytes());
        tokio::task::spawn_blocking(move || {
            let conn = self.0.lock().map_err(|_| INTERNAL)?;
            let (id, name) = conn
                .query_row(
                    "SELECT id, name FROM workspaces WHERE key_hash = ?1",
                    [&hash[..]],
                    |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
                )
                .optional()
                .map_err(|_| INTERNAL)?
                .ok_or(UNAUTHORIZED)?;
            action(&conn, id, name)
        })
        .await
        .map_err(|_| INTERNAL)?
    }
}

#[derive(Serialize)]
struct Project {
    id: i64,
    name: String,
}

#[derive(Serialize)]
struct Report {
    id: i64,
    project: String,
    work: String,
    variations: String,
    status: String,
    created_at: String,
}

#[derive(Serialize)]
struct Dashboard {
    name: String,
    projects: Vec<Project>,
    reports: Vec<Report>,
}

#[derive(Deserialize)]
struct NewProject {
    name: String,
}

#[derive(Deserialize)]
struct NewReport {
    project_id: i64,
    work: String,
    variations: String,
}

#[derive(Deserialize)]
struct Transition {
    status: String,
}

fn check(value: &str, max: usize) -> Result<&str, ApiError> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > max {
        return Err(INVALID);
    }
    Ok(value)
}

async fn dashboard(
    State(store): State<Store>,
    headers: HeaderMap,
) -> Result<Json<Dashboard>, ApiError> {
    store.access(headers, |conn, id, name| {
        let mut projects = conn.prepare("SELECT id,name FROM projects WHERE workspace=?1 ORDER BY id DESC").map_err(|_| INTERNAL)?;
        let projects = projects.query_map([id], |row| Ok(Project { id: row.get(0)?, name: row.get(1)? }))
            .and_then(|rows| rows.collect()).map_err(|_| INTERNAL)?;
        let mut reports = conn.prepare(
            "SELECT r.id,p.name,r.work,r.variations,r.status,r.created_at
             FROM reports r JOIN projects p ON r.project=p.id WHERE p.workspace=?1 ORDER BY r.id DESC"
        ).map_err(|_| INTERNAL)?;
        let reports = reports.query_map([id], |row| Ok(Report {
            id: row.get(0)?, project: row.get(1)?, work: row.get(2)?, variations: row.get(3)?,
            status: row.get(4)?, created_at: row.get(5)?,
        })).and_then(|rows| rows.collect()).map_err(|_| INTERNAL)?;
        Ok(Json(Dashboard { name, projects, reports }))
    }).await
}

async fn create_project(
    State(store): State<Store>,
    headers: HeaderMap,
    Json(input): Json<NewProject>,
) -> Result<StatusCode, ApiError> {
    store
        .access(headers, move |conn, id, _| {
            conn.execute(
                "INSERT INTO projects(workspace,name) VALUES (?1,?2)",
                params![id, check(&input.name, 120)?],
            )
            .map_err(|_| INTERNAL)?;
            Ok(StatusCode::CREATED)
        })
        .await
}

async fn create_report(
    State(store): State<Store>,
    headers: HeaderMap,
    Json(input): Json<NewReport>,
) -> Result<StatusCode, ApiError> {
    store
        .access(headers, move |conn, id, _| {
            let work = check(&input.work, 4000)?;
            let variations = input.variations.trim();
            if variations.chars().count() > 2000 {
                return Err(INVALID);
            }
            let written = conn
                .execute(
                    "INSERT INTO reports(project,work,variations)
             SELECT id,?1,?2 FROM projects WHERE id=?3 AND workspace=?4",
                    params![work, variations, input.project_id, id],
                )
                .map_err(|_| INTERNAL)?;
            if written == 0 {
                return Err(MISSING);
            }
            Ok(StatusCode::CREATED)
        })
        .await
}

async fn transition(
    State(store): State<Store>,
    headers: HeaderMap,
    Path(report_id): Path<i64>,
    Json(input): Json<Transition>,
) -> Result<StatusCode, ApiError> {
    store
        .access(headers, move |conn, id, _| {
            let previous = match input.status.as_str() {
                "Reviewed" => "Draft",
                "Submitted" => "Reviewed",
                _ => return Err(INVALID),
            };
            let written = conn
                .execute(
                    "UPDATE reports SET status=?1 WHERE id=?2 AND status=?3
             AND project IN (SELECT id FROM projects WHERE workspace=?4)",
                    params![input.status, report_id, previous, id],
                )
                .map_err(|_| INTERNAL)?;
            if written == 0 {
                return Err((
                    StatusCode::CONFLICT,
                    "Report unavailable or status changed. Refresh and try again.",
                ));
            }
            Ok(StatusCode::NO_CONTENT)
        })
        .await
}

pub fn routes(store: Store) -> Router {
    Router::new()
        .route(
            "/workspace",
            get(|| async { axum::response::Html(include_str!("../dist/workspace.html")) }),
        )
        .route(
            "/workspace.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../dist/workspace.js"),
                )
            }),
        )
        .route("/api/workspace", get(dashboard))
        .route("/api/workspace/projects", post(create_project))
        .route("/api/workspace/reports", post(create_report))
        .route("/api/workspace/reports/:id/status", post(transition))
        .layer(axum::middleware::from_fn(
            |request: axum::extract::Request, next: axum::middleware::Next| async move {
                let mut response = next.run(request).await;
                response.headers_mut().insert(
                    header::CACHE_CONTROL,
                    header::HeaderValue::from_static("no-store"),
                );
                response.headers_mut().insert(
                    header::CONTENT_SECURITY_POLICY,
                    header::HeaderValue::from_static(
                        "default-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'",
                    ),
                );
                response
            },
        ))
        .with_state(store)
}
