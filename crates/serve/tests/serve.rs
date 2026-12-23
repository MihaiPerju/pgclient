//! The browser reaches the same servers and queries as the desktop app, through a server only this machine and this token can use.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use pgclient_core::{Core, Error, SavedQueries, SecretStore, ServerBook, Workspace};
use pgclient_serve::{Served, router};
use serde_json::{Value, json};
use tower::ServiceExt;

const TOKEN: &str = "secret-token";
const PORT: u16 = 5480;

#[derive(Default)]
struct MemorySecrets(Mutex<HashMap<String, String>>);

impl SecretStore for MemorySecrets {
    fn get(&self, id: &str) -> Result<Option<String>, Error> {
        Ok(self.0.lock().unwrap().get(id).cloned())
    }
    fn set(&self, id: &str, secret: &str) -> Result<(), Error> {
        self.0.lock().unwrap().insert(id.into(), secret.into());
        Ok(())
    }
    fn delete(&self, id: &str) -> Result<(), Error> {
        self.0.lock().unwrap().remove(id);
        Ok(())
    }
}

struct Setup {
    app: axum::Router,
    _dir: tempfile::TempDir,
}

fn setup() -> Setup {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("servers.json");
    std::fs::write(
        &file,
        json!({ "version": 1, "servers": [
            { "name": "test", "host": "localhost", "port": 5435, "user": "pgclient", "password": "pgclient" },
        ]})
        .to_string(),
    )
    .unwrap();
    let workspace = Workspace {
        core: Core::new(),
        servers: ServerBook::new(
            dir.path().join("saved.json"),
            Arc::new(MemorySecrets::default()),
        )
        .with_file(file),
        queries: SavedQueries::new(dir.path().join("queries.json")),
    };
    let app = router(Arc::new(Served {
        workspace,
        token: TOKEN.into(),
        port: PORT,
    }));
    Setup { app, _dir: dir }
}

fn call(command: &str, args: Value) -> Request<Body> {
    Request::post(format!("/api/{command}"))
        .header("host", format!("127.0.0.1:{PORT}"))
        .header("x-pgclient-token", TOKEN)
        .header("content-type", "application/json")
        .body(Body::from(args.to_string()))
        .unwrap()
}

async fn send(app: &axum::Router, request: Request<Body>) -> (StatusCode, String) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

async fn reply(app: &axum::Router, command: &str, args: Value) -> Value {
    let (status, body) = send(app, call(command, args)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    serde_json::from_str(&body).unwrap()
}

async fn first_server_id(app: &axum::Router) -> String {
    reply(app, "list_servers", json!({})).await["servers"][0]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn lists_the_same_servers_as_the_desktop_app() {
    let s = setup();
    let listing = reply(&s.app, "list_servers", json!({})).await;
    assert_eq!(listing["servers"][0]["name"], "test");
}

#[tokio::test]
async fn a_saved_query_comes_back() {
    let s = setup();
    reply(
        &s.app,
        "save_query",
        json!({ "key": "tab-1", "text": "select 1" }),
    )
    .await;
    assert_eq!(
        reply(&s.app, "load_queries", json!({})).await,
        json!({ "tab-1": "select 1" })
    );
}

#[tokio::test]
async fn without_the_token_nothing_is_answered() {
    let s = setup();
    let mut request = call("list_servers", json!({}));
    request.headers_mut().remove("x-pgclient-token");
    assert_eq!(send(&s.app, request).await.0, StatusCode::UNAUTHORIZED);

    let mut request = call("list_servers", json!({}));
    request
        .headers_mut()
        .insert("x-pgclient-token", "guess".parse().unwrap());
    assert_eq!(send(&s.app, request).await.0, StatusCode::UNAUTHORIZED);
}

/// A web page elsewhere can point its own name at 127.0.0.1, so the name the browser asked for must be this machine's.
#[tokio::test]
async fn a_request_for_another_host_name_is_refused() {
    let s = setup();
    let mut request = call("list_servers", json!({}));
    request
        .headers_mut()
        .insert("host", format!("evil.example:{PORT}").parse().unwrap());
    assert_eq!(send(&s.app, request).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_request_from_another_site_is_refused() {
    let s = setup();
    let mut request = call("list_servers", json!({}));
    request
        .headers_mut()
        .insert("origin", "https://evil.example".parse().unwrap());
    assert_eq!(send(&s.app, request).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn localhost_by_name_is_this_machine_too() {
    let s = setup();
    let mut request = call("list_servers", json!({}));
    request
        .headers_mut()
        .insert("host", format!("localhost:{PORT}").parse().unwrap());
    request.headers_mut().insert(
        "origin",
        format!("http://localhost:{PORT}").parse().unwrap(),
    );
    assert_eq!(send(&s.app, request).await.0, StatusCode::OK);
}

#[tokio::test]
async fn an_unknown_command_is_not_found() {
    let s = setup();
    assert_eq!(
        send(&s.app, call("drop_everything", json!({}))).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn a_failure_comes_back_as_its_message() {
    let s = setup();
    let (status, body) = send(
        &s.app,
        call("list_databases", json!({ "serverId": "nope" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(serde_json::from_str::<String>(&body).is_ok(), "{body}");
}

#[tokio::test]
async fn the_page_knows_it_is_served() {
    let s = setup();
    let request = Request::get("/")
        .header("host", format!("127.0.0.1:{PORT}"))
        .body(Body::empty())
        .unwrap();
    let (status, body) = send(&s.app, request).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains(r#"<meta name="pgclient-serve""#), "{body}");
}

/// Needs the test Postgres from compose.test.yaml.
#[tokio::test]
async fn a_query_streams_its_id_then_its_events() {
    let s = setup();
    let id = first_server_id(&s.app).await;
    let (status, body) = send(
        &s.app,
        call(
            "run_query",
            json!({ "serverId": id, "database": "pgclient_test", "sql": "select 1 as one" }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let lines: Vec<Value> = body
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(lines[0]["id"].is_u64(), "{body}");
    let types: Vec<&str> = lines[1..]
        .iter()
        .map(|event| event["type"].as_str().unwrap())
        .collect();
    assert_eq!(
        types,
        ["result_started", "rows", "result_finished", "finished"]
    );
    assert_eq!(lines[2]["rows"], json!([["1"]]));
}
