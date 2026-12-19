//! A profile says whose servers these are, such as a client's or a personal project's, so the app can show one set at a time.

mod common;

use std::sync::Arc;

use common::MemorySecrets;
use pgclient_core::{ServerBook, ServerDraft};
use serde_json::json;

struct Setup {
    book: ServerBook,
    file: std::path::PathBuf,
    _dir: tempfile::TempDir,
}

fn setup() -> Setup {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("servers.json");
    let book = ServerBook::new(dir.path().join("saved.json"), Arc::new(MemorySecrets::default()))
        .with_file(file.clone());
    Setup { book, file, _dir: dir }
}

fn draft(name: &str, profile: Option<&str>) -> ServerDraft {
    ServerDraft {
        id: None,
        name: name.into(),
        host: "h".into(),
        port: 1,
        user: "u".into(),
        database: None,
        group: None,
        profile: profile.map(str::to_string),
        environment: None,
        password: None,
    }
}

fn profiles(book: &ServerBook) -> Vec<(String, Option<String>)> {
    book.list().unwrap().servers.into_iter().map(|server| (server.name, server.profile)).collect()
}

#[test]
fn a_server_in_the_file_carries_its_profile() {
    let s = setup();
    std::fs::write(
        &s.file,
        json!({ "version": 1, "servers": [
            { "name": "mailing", "host": "h", "user": "u", "profile": "fannilla" },
            { "name": "playground", "host": "h", "user": "u" },
        ]})
        .to_string(),
    )
    .unwrap();

    assert_eq!(
        profiles(&s.book),
        vec![("mailing".into(), Some("fannilla".into())), ("playground".into(), None)]
    );
}

#[test]
fn a_server_saved_in_the_app_keeps_its_profile() {
    let s = setup();
    s.book.save(draft("training", Some("personal"))).unwrap();

    assert_eq!(profiles(&s.book), vec![("training".into(), Some("personal".into()))]);
}

#[test]
fn an_empty_profile_is_no_profile() {
    let s = setup();
    s.book.save(draft("loose", Some("  "))).unwrap();

    assert_eq!(profiles(&s.book), vec![("loose".into(), None)]);
}

#[test]
fn export_and_import_carry_the_profile() {
    let s = setup();
    s.book.save(draft("control", Some("swans"))).unwrap();
    let exported = s.book.export(false).unwrap();

    let other = setup();
    other.book.import(&exported).unwrap();

    assert_eq!(profiles(&other.book), vec![("control".into(), Some("swans".into()))]);
}
