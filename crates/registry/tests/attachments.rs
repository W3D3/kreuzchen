//! Ticket attachments: staged uploads, atomic ticket creation, downloads and cleanup.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use argon2::password_hash::{rand_core::OsRng, PasswordHasher, SaltString};
use argon2::Argon2;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use axum::Router;
use base64::Engine;
use http_body_util::BodyExt;
use kreuzchen_engine::attachment::{MAX_FILE, MAX_FILES};
use kreuzchen_registry::{load, router, UPLOADS_PER_HOUR};
use serde_json::{json, Value};
use tower::ServiceExt;

const TOKEN: &str = "admin-token-fuer-tests";

fn setup() -> tempfile::TempDir {
    let key_hash = Argon2::default()
        .hash_password(b"secret", &SaltString::generate(&mut OsRng))
        .unwrap()
        .to_string();
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("definitions")).unwrap();
    fs::write(
        dir.path().join("config.yaml"),
        format!(
            "practices:\n  - user: practice_a\n    key_hash: {key_hash:?}\n    questionnaires: []\n  - user: practice_b\n    key_hash: {key_hash:?}\n    questionnaires: []\n"
        ),
    )
    .unwrap();
    dir
}

fn app_with(dir: &Path, min_free: u64) -> Router {
    router(
        load(dir).unwrap(),
        Some(TOKEN),
        None,
        Default::default(),
        min_free,
    )
}

fn app(dir: &Path) -> Router {
    app_with(dir, 0)
}

fn basic(user: &str) -> String {
    format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(format!("{user}:secret"))
    )
}

async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    auth: &str,
    body: impl Into<Body>,
) -> (StatusCode, HeaderMap, Vec<u8>) {
    let r = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", auth)
        .body(body.into())
        .unwrap();
    let resp = app.clone().oneshot(r).await.unwrap();
    let (parts, body) = resp.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes().to_vec();
    (parts.status, parts.headers, bytes)
}

/// Uploads `bytes` as `name` for `user`: `(status, response JSON or error text)`.
async fn upload(app: &Router, user: &str, name: &str, bytes: Vec<u8>) -> (StatusCode, Value) {
    let q: String = name
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    let (s, _, body) = call(
        app,
        "POST",
        &format!("/v1/uploads?name={q}"),
        &basic(user),
        bytes,
    )
    .await;
    let v = serde_json::from_slice(&body)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&body).into()));
    (s, v)
}

async fn create(app: &Router, user: &str, ids: &[&str]) -> (StatusCode, String) {
    let t = json!({
        "type": "questionnaire_request",
        "subject": "Neuer Testbogen",
        "message": "Für 6–10 Jahre, Items 3 und 7 umgepolt.",
        "app_version": "0.8.0",
        "os": "linux",
        "attachments": ids,
    });
    let r = Request::builder()
        .method("POST")
        .uri("/v1/tickets")
        .header("authorization", basic(user))
        .header("content-type", "application/json")
        .body(Body::from(t.to_string()))
        .unwrap();
    let resp = app.clone().oneshot(r).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

fn pdf(n: usize) -> Vec<u8> {
    let mut v = b"%PDF-1.4\n".to_vec();
    v.resize(n.max(9), b'x');
    v
}

fn jpeg() -> Vec<u8> {
    let mut v = vec![0xFF, 0xD8, 0xFF, 0xE0];
    v.extend_from_slice(&[7; 300]);
    v
}

fn png() -> Vec<u8> {
    let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
    v.extend_from_slice(&[1; 200]);
    v
}

/// Files under `dir`, recursively, relative.
fn files(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(
                files(&p)
                    .into_iter()
                    .map(|f| format!("{}/{f}", e.file_name().to_string_lossy())),
            );
        } else {
            out.push(e.file_name().to_string_lossy().into_owned());
        }
    }
    out.sort();
    out
}

fn id(v: &Value) -> &str {
    v["id"].as_str().unwrap()
}

#[tokio::test]
async fn request_with_attachments_end_to_end() {
    let dir = setup();
    let a = app(dir.path());
    let (s, p1) = upload(&a, "practice_a", "Bogen Seite 1.pdf", pdf(2000)).await;
    assert_eq!(s, StatusCode::CREATED, "{p1}");
    assert_eq!(p1["name"], "Bogen Seite 1.pdf");
    assert_eq!(p1["size"], 2000);
    assert_eq!(p1["type"], "application/pdf");
    let (_, j) = upload(&a, "practice_a", "IMG_0001.JPG", jpeg()).await;
    let (_, g) = upload(&a, "practice_a", "scan.png", png()).await;
    assert_eq!(j["type"], "image/jpeg");
    assert_eq!(g["type"], "image/png");

    let (s, body) = create(&a, "practice_a", &[id(&p1), id(&j), id(&g)]).await;
    assert_eq!(s, StatusCode::CREATED, "{body}");
    assert_eq!(
        files(&dir.path().join("tickets")),
        [
            "000001.json",
            "000001/attachments/1.pdf",
            "000001/attachments/2.jpg",
            "000001/attachments/3.png"
        ]
    );
    assert_eq!(files(&dir.path().join("uploads")), Vec::<String>::new());
    assert_eq!(
        fs::read(dir.path().join("tickets/000001/attachments/2.jpg")).unwrap(),
        jpeg()
    );

    // The practice sees names and sizes of its own ticket's files.
    let (_, _, list) = call(
        &a,
        "GET",
        "/v1/tickets",
        &basic("practice_a"),
        Body::empty(),
    )
    .await;
    let list: Value = serde_json::from_slice(&list).unwrap();
    assert_eq!(list[0]["type"], "questionnaire_request");
    assert_eq!(
        list[0]["attachments"],
        json!([{"id": 1, "name": "Bogen Seite 1.pdf", "size": 2000, "type": "application/pdf"},
               {"id": 2, "name": "IMG_0001.JPG", "size": 304, "type": "image/jpeg"},
               {"id": 3, "name": "scan.png", "size": 208, "type": "image/png"}])
    );

    // Admin download: type, attachment disposition with the (encoded) name, nosniff.
    let bearer = format!("Bearer {TOKEN}");
    let (s, h, bytes) = call(
        &a,
        "GET",
        "/admin/api/tickets/1/attachments/1",
        &bearer,
        Body::empty(),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(bytes, pdf(2000));
    assert_eq!(h["content-type"], "application/pdf");
    assert_eq!(
        h["content-disposition"],
        "attachment; filename=\"Bogen Seite 1.pdf\"; filename*=UTF-8''Bogen%20Seite%201.pdf"
    );
    assert_eq!(h["x-content-type-options"], "nosniff");
    let (_, _, admin_list) = call(&a, "GET", "/admin/api/tickets", &bearer, Body::empty()).await;
    let admin_list: Value = serde_json::from_slice(&admin_list).unwrap();
    assert_eq!(admin_list[0]["attachments"].as_array().unwrap().len(), 3);
    let (s, ..) = call(
        &a,
        "GET",
        "/admin/api/tickets/1/attachments/4",
        &bearer,
        Body::empty(),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, ..) = call(
        &a,
        "GET",
        "/admin/api/tickets/1/attachments/1",
        &basic("practice_a"),
        Body::empty(),
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    // The practice may fetch its own files, never another practice's.
    let (s, _, bytes) = call(
        &a,
        "GET",
        "/v1/tickets/1/attachments/2",
        &basic("practice_a"),
        Body::empty(),
    )
    .await;
    assert_eq!((s, bytes), (StatusCode::OK, jpeg()));
    let (s, _, bytes) = call(
        &a,
        "GET",
        "/v1/tickets/1/attachments/2",
        &basic("practice_b"),
        Body::empty(),
    )
    .await;
    assert_eq!((s, bytes.is_empty()), (StatusCode::NOT_FOUND, true));
    let (s, ..) = call(
        &a,
        "GET",
        "/v1/tickets/1/attachments/2",
        "Basic eDp5",
        Body::empty(),
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn type_is_decided_by_content() {
    let dir = setup();
    let a = app(dir.path());
    for (name, bytes) in [
        (
            "fragebogen.pdf",
            b"PK\x03\x04 kein pdf, sondern zip".to_vec(),
        ),
        ("bild.jpg", b"<html><script>".to_vec()),
        ("leer.pdf", Vec::new()),
    ] {
        let (s, v) = upload(&a, "practice_a", name, bytes).await;
        assert_eq!(s, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{name}: {v}");
    }
    // A real PDF named .jpg keeps its type; the name gets the right extension.
    let (s, v) = upload(&a, "practice_a", "foto.jpg", pdf(50)).await;
    assert_eq!(
        (s, &v["type"], &v["name"]),
        (
            StatusCode::CREATED,
            &json!("application/pdf"),
            &json!("foto.jpg.pdf")
        )
    );
    assert_eq!(
        files(&dir.path().join("uploads")).len(),
        2,
        "only the accepted one stays"
    );
}

#[tokio::test]
async fn names_never_become_paths() {
    let dir = setup();
    let a = app(dir.path());
    let (s, v) = upload(&a, "practice_a", "../../config.yaml/../evil.pdf", pdf(20)).await;
    assert_eq!(s, StatusCode::CREATED);
    assert_eq!(v["name"], "evil.pdf");
    let (s, _) = create(&a, "practice_a", &[id(&v)]).await;
    assert_eq!(s, StatusCode::CREATED);
    assert!(!dir.path().parent().unwrap().join("evil.pdf").exists());
    assert_eq!(
        files(&dir.path().join("tickets/000001")),
        ["attachments/1.pdf"]
    );
    // Upload ids are checked before they touch a path.
    for bad in ["../config.yaml", "../tickets/000001", "000001"] {
        let (s, body) = create(&a, "practice_a", &[bad]).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{bad}: {body}");
    }
    assert!(dir.path().join("config.yaml").exists());
}

#[tokio::test]
async fn uploads_belong_to_their_practice() {
    let dir = setup();
    let a = app(dir.path());
    let (_, v) = upload(&a, "practice_a", "a.pdf", pdf(20)).await;
    let (s, body) = create(&a, "practice_b", &[id(&v)]).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{body}");
    assert!(!dir.path().join("tickets/000001.json").exists());
}

#[tokio::test]
async fn failed_creation_leaves_no_ticket_and_keeps_the_uploads() {
    let dir = setup();
    let a = app(dir.path());
    let (_, ok) = upload(&a, "practice_a", "a.pdf", pdf(20)).await;
    let (s, body) = create(
        &a,
        "practice_a",
        &[id(&ok), "0123456789abcdef0123456789abcdef"],
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(body.contains("attachments[1]"), "{body}");
    assert_eq!(files(&dir.path().join("tickets")), Vec::<String>::new());
    // A retry with the same, still staged upload succeeds.
    assert_eq!(
        create(&a, "practice_a", &[id(&ok)]).await.0,
        StatusCode::CREATED
    );
    let (s, _) = create(&a, "practice_a", &[id(&ok)]).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "an upload is used once");
}

#[tokio::test]
async fn per_file_limit_and_no_partial_leftovers() {
    let dir = setup();
    let a = app(dir.path());
    let (s, v) = upload(&a, "practice_a", "gross.pdf", pdf(MAX_FILE as usize + 1)).await;
    assert_eq!(s, StatusCode::PAYLOAD_TOO_LARGE, "{v}");
    assert!(v.as_str().unwrap().contains("25 MB"), "{v}");
    assert_eq!(files(&dir.path().join("uploads")), Vec::<String>::new());
    let (s, _) = upload(&a, "practice_a", "genau.pdf", pdf(MAX_FILE as usize)).await;
    assert_eq!(s, StatusCode::CREATED);
}

#[tokio::test]
async fn count_limit_and_oldest_uploads_make_room() {
    let dir = setup();
    let a = app(dir.path());
    let mut ids = Vec::new();
    for i in 0..=MAX_FILES {
        let (s, v) = upload(&a, "practice_a", &format!("{i}.pdf"), pdf(20)).await;
        assert_eq!(s, StatusCode::CREATED);
        ids.push(id(&v).to_owned());
    }
    let all: Vec<&str> = ids.iter().map(String::as_str).collect();
    let (s, body) = create(&a, "practice_a", &all).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(body.contains("höchstens 10"), "{body}");
    // The 11th upload dropped the oldest unused one.
    let (s, body) = create(&a, "practice_a", &all[..MAX_FILES]).await;
    assert!(
        s == StatusCode::BAD_REQUEST && body.contains("attachments[0]"),
        "{body}"
    );
    assert_eq!(
        create(&a, "practice_a", &all[1..]).await.0,
        StatusCode::CREATED
    );
}

#[tokio::test]
async fn total_limit() {
    let dir = setup();
    let a = app(dir.path());
    let mut ids = Vec::new();
    // 4 × 25 MB is the most one request may carry; a fifth file pushes out the oldest.
    for i in 0..5 {
        let (s, v) = upload(
            &a,
            "practice_a",
            &format!("{i}.pdf"),
            pdf(MAX_FILE as usize),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED);
        ids.push(id(&v).to_owned());
    }
    let all: Vec<&str> = ids.iter().map(String::as_str).collect();
    let (s, body) = create(&a, "practice_a", &all).await;
    assert!(
        s == StatusCode::BAD_REQUEST && body.contains("attachments[0]"),
        "{body}"
    );
    assert_eq!(
        create(&a, "practice_a", &all[1..]).await.0,
        StatusCode::CREATED
    );
}

#[tokio::test]
async fn refuses_when_the_disk_is_nearly_full() {
    let dir = setup();
    let a = app_with(dir.path(), u64::MAX / 2);
    let (s, v) = upload(&a, "practice_a", "a.pdf", pdf(20)).await;
    assert_eq!(s, StatusCode::INSUFFICIENT_STORAGE);
    assert!(v.as_str().unwrap().contains("Speicher"), "{v}");
    assert_eq!(files(&dir.path().join("uploads")), Vec::<String>::new());
    // Tickets without attachments still work.
    assert_eq!(create(&a, "practice_a", &[]).await.0, StatusCode::CREATED);
}

#[tokio::test]
async fn uploads_are_rate_limited() {
    let dir = setup();
    let a = app(dir.path());
    for _ in 0..UPLOADS_PER_HOUR {
        assert_eq!(
            upload(&a, "practice_a", "a.pdf", pdf(20)).await.0,
            StatusCode::CREATED
        );
    }
    assert_eq!(
        upload(&a, "practice_a", "a.pdf", pdf(20)).await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        upload(&a, "practice_b", "a.pdf", pdf(20)).await.0,
        StatusCode::CREATED
    );
}

#[tokio::test]
async fn startup_clears_dead_uploads_and_orphan_folders() {
    let dir = setup();
    let (up, tickets) = (dir.path().join("uploads"), dir.path().join("tickets"));
    fs::create_dir_all(&up).unwrap();
    fs::create_dir_all(tickets.join("000007/attachments")).unwrap();
    fs::write(tickets.join("000007/attachments/1.pdf"), pdf(20)).unwrap();
    let old = SystemTime::now() - Duration::from_secs(2 * 3600);
    for name in ["aaaa.part", "bbbb.bin", "cccc.json"] {
        let f = fs::File::create(up.join(name)).unwrap();
        f.set_modified(old).unwrap();
    }
    // A fresh .part belongs to a running upload and stays.
    fs::write(up.join("dddd.part"), b"%PDF").unwrap();
    let _a = app(dir.path());
    assert_eq!(files(&up), ["dddd.part"]);
    assert_eq!(files(&tickets), Vec::<String>::new());
}

#[tokio::test]
async fn other_routes_keep_their_small_body_limit() {
    let dir = setup();
    let a = app(dir.path());
    let big = json!({"type": "bug", "subject": "x", "message": "y".repeat(70_000),
                     "app_version": "1", "os": "linux"});
    let r = Request::builder()
        .method("POST")
        .uri("/v1/tickets")
        .header("authorization", basic("practice_a"))
        .header("content-type", "application/json")
        .body(Body::from(big.to_string()))
        .unwrap();
    assert_eq!(
        a.clone().oneshot(r).await.unwrap().status(),
        StatusCode::PAYLOAD_TOO_LARGE
    );
}
