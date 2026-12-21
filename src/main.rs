use axum::{
    extract::{DefaultBodyLimit, Json},
    http::{header, StatusCode},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
mod workspace;

#[derive(Deserialize)]
struct Input {
    project: String,
    work: String,
    variations: String,
}

#[derive(Serialize)]
struct Draft {
    report: String,
}

async fn prepare(Json(input): Json<Input>) -> Result<Json<Draft>, (StatusCode, &'static str)> {
    let project = input.project.trim();
    let work = input.work.trim();
    let variations = input.variations.trim();
    if project.is_empty()
        || work.is_empty()
        || project.chars().count() > 120
        || work.chars().count() > 4000
        || variations.chars().count() > 2000
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "Check the required fields and character limits.",
        ));
    }
    let variations = if variations.is_empty() {
        "None recorded."
    } else {
        variations
    };
    Ok(Json(Draft {
        report: format!("DAILY SITE REPORT · DRAFT\n{project}\n\nWORK COMPLETED\n{work}\n\nVARIATIONS TO REVIEW\n{variations}\n\nConfirm scope, approval and supporting evidence before including a variation in a progress claim."),
    }))
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let data = workspace::Store::open()?;
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => {}
        [command, name] if command == "create-workspace" => {
            println!("{}", data.create_workspace(name)?);
            return Ok(());
        }
        _ => {
            return Err(std::io::Error::other(
                "Usage: fieldflow [create-workspace NAME]",
            ))
        }
    }
    let app = Router::new()
        .merge(workspace::routes(data))
        .route(
            "/",
            get(|| async { axum::response::Html(include_str!("../dist/index.html")) }),
        )
        .route(
            "/styles.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../dist/styles.css"),
                )
            }),
        )
        .route(
            "/report.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../dist/report.css"),
                )
            }),
        )
        .route(
            "/script.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../dist/script.js"),
                )
            }),
        )
        .route(
            "/robots.txt",
            get(|| async { include_str!("../dist/robots.txt") }),
        )
        .route(
            "/sitemap.xml",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
                    include_str!("../dist/sitemap.xml"),
                )
            }),
        )
        .route("/healthz", get(|| async { "ok" }))
        .route("/api/report", post(prepare))
        .layer(DefaultBodyLimit::max(64 * 1024));
    let address = std::env::var("FIELD_FLOW_ADDRESS").unwrap_or_else(|_| "127.0.0.1:18766".into());
    let listener = tokio::net::TcpListener::bind(&address).await?;
    println!("FieldFlow listening on http://{}", listener.local_addr()?);
    axum::serve(listener, app).await
}
