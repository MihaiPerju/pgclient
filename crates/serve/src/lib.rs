//! The web UI and the commands the desktop app has, over HTTP on this machine only, so PgClient also runs in a browser tab.
// Handlers return a Response either way; boxing the error side buys nothing.
#![allow(clippy::result_large_err)]

use std::sync::Arc;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use pgclient_core::{Change, ServerDraft, Stop, Workspace};
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio_stream::StreamExt;
use tokio_stream::wrappers::ReceiverStream;

pub const TOKEN_HEADER: &str = "x-pgclient-token";

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
#[allow_missing = true]
struct Assets;

pub struct Served {
    pub workspace: Workspace,
    pub token: String,
    pub port: u16,
}

type Shared = Arc<Served>;

pub fn router(served: Shared) -> Router {
    Router::new()
        .route(
            "/api/{command}",
            post(api).layer(middleware::from_fn_with_state(served.clone(), token_only)),
        )
        .fallback(asset)
        .layer(middleware::from_fn_with_state(
            served.clone(),
            this_machine_only,
        ))
        .with_state(served)
}

/// A site elsewhere can point its own name at 127.0.0.1, or post here from its page; neither gets an answer.
async fn this_machine_only(State(served): State<Shared>, request: Request, next: Next) -> Response {
    let ours = |authority: &str| {
        [
            format!("127.0.0.1:{}", served.port),
            format!("localhost:{}", served.port),
        ]
        .iter()
        .any(|own| own == authority)
    };
    let headers = request.headers();
    let host_ok = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .is_some_and(ours);
    let origin_ok = match headers.get(header::ORIGIN).map(|v| v.to_str()) {
        None => true,
        Some(Ok(origin)) => origin.strip_prefix("http://").is_some_and(ours),
        Some(Err(_)) => false,
    };
    if host_ok && origin_ok {
        next.run(request).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
}

async fn token_only(State(served): State<Shared>, request: Request, next: Next) -> Response {
    let given = request
        .headers()
        .get(TOKEN_HEADER)
        .and_then(|v| v.to_str().ok());
    if given == Some(served.token.as_str()) {
        next.run(request).await
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}

/// The page, marked so it talks to this server and not to the demo data.
fn index() -> Response {
    let Some(file) = Assets::get("index.html") else {
        return (
            StatusCode::NOT_FOUND,
            "web/dist is missing: build the web app first",
        )
            .into_response();
    };
    let page = String::from_utf8_lossy(&file.data).replacen(
        "<head>",
        r#"<head><meta name="pgclient-serve" />"#,
        1,
    );
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        page,
    )
        .into_response()
}

async fn asset(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    match Assets::get(path).filter(|_| !path.is_empty() && path != "index.html") {
        Some(file) => (
            [(header::CONTENT_TYPE, file.metadata.mimetype().to_string())],
            file.data,
        )
            .into_response(),
        None => index(),
    }
}

fn failed(error: impl std::fmt::Display) -> Response {
    (StatusCode::BAD_REQUEST, axum::Json(error.to_string())).into_response()
}

fn args<T: DeserializeOwned>(body: &Bytes) -> Result<T, Response> {
    let body: &[u8] = if body.is_empty() { b"{}" } else { body };
    serde_json::from_slice(body).map_err(failed)
}

fn answer<T: serde::Serialize, E: std::fmt::Display>(result: Result<T, E>) -> Response {
    match result {
        Ok(value) => axum::Json(value).into_response(),
        Err(error) => failed(error),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OnServer {
    server_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OnDatabase {
    server_id: String,
    database: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OnTable {
    server_id: String,
    database: String,
    schema: String,
    table: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WithSql {
    server_id: String,
    database: String,
    sql: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StopSession {
    server_id: String,
    database: String,
    pid: i32,
    how: Stop,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApplyChanges {
    server_id: String,
    database: String,
    schema: String,
    table: String,
    changes: Vec<Change>,
}

#[derive(Deserialize)]
struct Draft {
    draft: ServerDraft,
}

#[derive(Deserialize)]
struct Id {
    id: String,
}

#[derive(Deserialize)]
struct RunId {
    id: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Export {
    include_passwords: bool,
}

#[derive(Deserialize)]
struct Text {
    text: String,
}

#[derive(Deserialize)]
struct Query {
    key: String,
    text: String,
}

/// The desktop app's commands, by the same names and with the same arguments.
async fn api(State(served): State<Shared>, Path(command): Path<String>, body: Bytes) -> Response {
    match run(&served, &command, &body).await {
        Ok(response) | Err(response) => response,
    }
}

async fn run(served: &Served, command: &str, body: &Bytes) -> Result<Response, Response> {
    let w = &served.workspace;
    let server = |id: &str| w.servers.config_of(id).map_err(failed);
    Ok(match command {
        "list_servers" => answer(w.servers.list()),
        "save_server" => answer(w.servers.save(args::<Draft>(body)?.draft)),
        "remove_server" => answer(w.servers.remove(&args::<Id>(body)?.id)),
        "export_servers" => answer(w.servers.export(args::<Export>(body)?.include_passwords)),
        "import_servers" => answer(w.servers.import(&args::<Text>(body)?.text)),
        "load_queries" => axum::Json(w.queries.load()).into_response(),
        "save_query" => {
            let a: Query = args(body)?;
            answer(w.queries.save(&a.key, &a.text))
        }
        "list_databases" => answer(
            w.core
                .list_databases(&server(&args::<OnServer>(body)?.server_id)?)
                .await,
        ),
        "list_tables" => {
            let a: OnDatabase = args(body)?;
            answer(
                w.core
                    .list_tables(&server(&a.server_id)?, &a.database)
                    .await,
            )
        }
        "catalog" => {
            let a: OnDatabase = args(body)?;
            answer(w.core.catalog(&server(&a.server_id)?, &a.database).await)
        }
        "list_columns" => {
            let a: OnTable = args(body)?;
            answer(
                w.core
                    .list_columns(&server(&a.server_id)?, &a.database, &a.schema, &a.table)
                    .await,
            )
        }
        "metrics" => {
            let a: OnDatabase = args(body)?;
            answer(w.core.metrics(&server(&a.server_id)?, &a.database).await)
        }
        "sessions" => {
            let a: OnDatabase = args(body)?;
            answer(w.core.sessions(&server(&a.server_id)?, &a.database).await)
        }
        "stop_session" => {
            let a: StopSession = args(body)?;
            answer(
                w.core
                    .stop_session(&server(&a.server_id)?, &a.database, a.pid, a.how)
                    .await,
            )
        }
        "describe_result" => {
            let a: WithSql = args(body)?;
            answer(
                w.core
                    .source_of(&server(&a.server_id)?, &a.database, &a.sql)
                    .await,
            )
        }
        "apply_changes" => {
            let a: ApplyChanges = args(body)?;
            answer(
                w.core
                    .apply_changes(
                        &server(&a.server_id)?,
                        &a.database,
                        &a.schema,
                        &a.table,
                        &a.changes,
                    )
                    .await,
            )
        }
        "cancel_query" => {
            w.core.cancel(args::<RunId>(body)?.id).await;
            axum::Json(()).into_response()
        }
        "run_query" => {
            let a: WithSql = args(body)?;
            let run = w
                .core
                .run_query(&server(&a.server_id)?, &a.database, &a.sql)
                .await
                .map_err(failed)?;
            stream(run)
        }
        _ => StatusCode::NOT_FOUND.into_response(),
    })
}

/// One JSON object per line: the run's id first, then each event as the query produces it.
fn stream(run: pgclient_core::QueryRun) -> Response {
    let first = tokio_stream::once(json!({ "id": run.id }));
    let events = ReceiverStream::new(run.events)
        .map(|event| serde_json::to_value(event).unwrap_or(Value::Null));
    let lines = first
        .chain(events)
        .map(|value| Ok::<_, std::convert::Infallible>(format!("{value}\n")));
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        "application/x-ndjson".parse().unwrap(),
    );
    headers.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    (headers, Body::from_stream(lines)).into_response()
}
