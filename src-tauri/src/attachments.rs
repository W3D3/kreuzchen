//! Ticket attachments on the client side: checking picked files the way the server will, and
//! uploading and downloading them over the practice's Bibliothek connection.

use crate::registry::{BAD_URL, Connection, INVALID_ANSWER, UNREACHABLE, client, ticket_error};
use kreuzchen_engine::attachment;
use reqwest::{StatusCode, Url};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, time::Duration};

const NO_ATTACHMENTS: &str =
    "Der Bibliotheksserver unterstützt noch keine Anhänge – bitte Server aktualisieren.";
/// Per attachment request: a 25 MB file needs minutes on a slow line, unlike the 10 s default.
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// A file on a ticket, or a finished upload (then `id` is the upload id, a string).
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Attachment<Id = u64> {
    pub id: Id,
    pub name: String,
    pub size: u64,
    #[serde(rename = "type")]
    pub mime: String,
}

/// A file picked for a ticket, checked as the server will check it: size and type by content.
#[derive(Serialize, Debug, PartialEq)]
pub struct FileCheck {
    pub path: String,
    pub name: String,
    pub size: u64,
    #[serde(rename = "type")]
    pub mime: Option<&'static str>,
    pub error: Option<String>,
}

pub fn check_file(path: &Path) -> FileCheck {
    use std::io::Read;
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let mut out = FileCheck {
        path: path.to_string_lossy().into_owned(),
        name,
        size: 0,
        mime: None,
        error: None,
    };
    let mut head = Vec::new();
    let read = fs::File::open(path).and_then(|f| {
        out.size = f.metadata()?.len();
        f.take(attachment::SNIFF_LEN as u64).read_to_end(&mut head)
    });
    out.error = if read.is_err() || !path.is_file() {
        Some("Datei nicht lesbar".into())
    } else if out.size > attachment::MAX_FILE {
        Some(format!(
            "Zu groß – höchstens {} MB je Datei",
            attachment::MAX_FILE / 1024 / 1024
        ))
    } else {
        out.mime = attachment::sniff(&head).map(|k| k.mime);
        out.mime
            .is_none()
            .then(|| "Kein PDF, JPEG, PNG oder HEIC".to_string())
    };
    out
}

/// German message for a failed upload; the server's own text names the limit, never content.
fn upload_error(status: StatusCode, body: &[u8]) -> String {
    match status {
        StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED => NO_ATTACHMENTS.into(),
        StatusCode::PAYLOAD_TOO_LARGE
        | StatusCode::UNSUPPORTED_MEDIA_TYPE
        | StatusCode::INSUFFICIENT_STORAGE => String::from_utf8_lossy(body).trim().to_owned(),
        s => ticket_error(s, body),
    }
}

const FILE_MISSING: &str = "Die Datei fehlt auf dem Server.";

/// German message for a failed download. The server listed the file, so it supports attachments:
/// a 404 means the file (or its ticket) is gone, not an old server.
fn download_error(status: StatusCode, body: &[u8]) -> String {
    match status {
        StatusCode::NOT_FOUND => FILE_MISSING.into(),
        s => upload_error(s, body),
    }
}

/// Uploads one attachment for the next ticket; `progress` sees the bytes sent so far.
pub async fn upload_attachment(
    c: &Connection,
    path: &Path,
    progress: impl Fn(u64) + Send + Sync + 'static,
) -> Result<Attachment<String>, String> {
    let check = check_file(path);
    if let Some(e) = check.error {
        return Err(e);
    }
    // shortcut: reads the whole file (≤ 25 MB) into memory; stream from disk if limits grow.
    let data = fs::read(path).map_err(|_| "Datei nicht lesbar".to_string())?;
    let mut url = Url::parse(&c.url).map_err(|_| BAD_URL.to_string())?;
    url.path_segments_mut()
        .map_err(|()| BAD_URL.to_string())?
        .pop_if_empty()
        .extend(["v1", "uploads"]);
    url.query_pairs_mut().append_pair("name", &check.name);
    let len = data.len() as u64;
    let chunks: Vec<Vec<u8>> = data.chunks(64 * 1024).map(<[u8]>::to_vec).collect();
    let mut sent = 0;
    // Counted as hyper pulls each chunk, so progress follows the actual send.
    use futures_util::StreamExt;
    let body = futures_util::stream::iter(chunks).map(move |c| {
        sent += c.len() as u64;
        progress(sent);
        Ok::<_, std::io::Error>(c)
    });
    let resp = client()
        .post(url)
        .timeout(UPLOAD_TIMEOUT)
        .basic_auth(&c.user, Some(&c.key))
        .header(reqwest::header::CONTENT_LENGTH, len)
        .body(reqwest::Body::wrap_stream(body))
        .send()
        .await
        .map_err(|_| UNREACHABLE.to_string())?;
    let status = resp.status();
    let bytes = resp.bytes().await.map_err(|_| UNREACHABLE.to_string())?;
    if !status.is_success() {
        return Err(upload_error(status, &bytes));
    }
    serde_json::from_slice(&bytes).map_err(|_| INVALID_ANSWER.into())
}

/// The bytes of attachment `n` of the practice's own ticket `id`.
pub async fn download_attachment(c: &Connection, id: u64, n: u64) -> Result<Vec<u8>, String> {
    let mut url = Url::parse(&c.url).map_err(|_| BAD_URL.to_string())?;
    url.path_segments_mut()
        .map_err(|()| BAD_URL.to_string())?
        .pop_if_empty()
        .extend([
            "v1",
            "tickets",
            &id.to_string(),
            "attachments",
            &n.to_string(),
        ]);
    let resp = client()
        .get(url)
        .timeout(UPLOAD_TIMEOUT)
        .basic_auth(&c.user, Some(&c.key))
        .send()
        .await
        .map_err(|_| UNREACHABLE.to_string())?;
    let status = resp.status();
    let bytes = resp.bytes().await.map_err(|_| UNREACHABLE.to_string())?;
    if !status.is_success() {
        return Err(download_error(status, &bytes));
    }
    Ok(bytes.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::tests::{conn, registry};
    use crate::registry::{
        NewTicket, TicketForm, TicketKind, WRONG_KEY, list_tickets, send_ticket,
    };

    #[test]
    fn files_are_checked_by_content() {
        let d = tempfile::tempdir().unwrap();
        let write = |name: &str, bytes: &[u8]| {
            let p = d.path().join(name);
            fs::write(&p, bytes).unwrap();
            p
        };
        let ok = check_file(&write("bogen.pdf", b"%PDF-1.4 x"));
        assert_eq!(
            (ok.name.as_str(), ok.size, ok.mime, ok.error),
            ("bogen.pdf", 10, Some("application/pdf"), None)
        );
        let fake = check_file(&write("foto.jpg", b"PK\x03\x04 zip"));
        assert_eq!(fake.error.as_deref(), Some("Kein PDF, JPEG, PNG oder HEIC"));
        let big = write("gross.pdf", b"%PDF-");
        fs::File::options()
            .write(true)
            .open(&big)
            .unwrap()
            .set_len(attachment::MAX_FILE + 1)
            .unwrap();
        assert!(check_file(&big).error.unwrap().contains("25 MB"));
        assert_eq!(
            check_file(&d.path().join("fehlt.pdf")).error.as_deref(),
            Some("Datei nicht lesbar")
        );
        assert_eq!(
            check_file(d.path()).error.as_deref(),
            Some("Datei nicht lesbar")
        );
    }

    #[tokio::test]
    async fn attachments_end_to_end() {
        let (url, dir) = registry().await;
        let c = conn(&url, "secret");
        let files = tempfile::tempdir().unwrap();
        let pdf = files.path().join("Testbogen.pdf");
        let mut bytes = b"%PDF-1.4\n".to_vec();
        bytes.resize(200 * 1024, b'x');
        fs::write(&pdf, &bytes).unwrap();
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let s2 = seen.clone();
        let up = upload_attachment(&c, &pdf, move |n| s2.lock().unwrap().push(n))
            .await
            .unwrap();
        assert_eq!(
            (up.name.as_str(), up.size, up.mime.as_str()),
            ("Testbogen.pdf", 200 * 1024, "application/pdf")
        );
        let seen = seen.lock().unwrap().clone();
        assert!(seen.len() > 1 && seen.is_sorted(), "{seen:?}");
        assert_eq!(seen.last(), Some(&(200 * 1024)));

        let f = TicketForm {
            kind: TicketKind::QuestionnaireRequest,
            subject: "Testbogen".into(),
            message: "Für 6–10 Jahre.".into(),
            reply_email: None,
        };
        let ids = [up.id];
        let t = NewTicket {
            form: &f,
            questionnaire: None,
            app_version: "0.8.0",
            os: "linux",
            attachments: &ids,
        };
        assert_eq!(
            serde_json::to_value(&t).unwrap()["type"],
            "questionnaire_request"
        );
        assert_eq!(send_ticket(&c, &t).await, Ok(1));
        assert!(dir.path().join("tickets/000001/attachments/1.pdf").exists());
        let list = list_tickets(&c).await.unwrap();
        assert_eq!(
            list[0].attachments,
            [Attachment {
                id: 1,
                name: "Testbogen.pdf".into(),
                size: 200 * 1024,
                mime: "application/pdf".into()
            }]
        );
        assert_eq!(download_attachment(&c, 1, 1).await.unwrap(), bytes);
        assert_eq!(
            download_attachment(&c, 1, 9).await,
            Err(FILE_MISSING.into())
        );

        let zip = files.path().join("x.pdf");
        fs::write(&zip, b"PK\x03\x04").unwrap();
        assert!(upload_attachment(&c, &zip, |_| ()).await.is_err());
    }

    #[test]
    fn upload_errors_in_german() {
        assert_eq!(upload_error(StatusCode::NOT_FOUND, b""), NO_ATTACHMENTS);
        assert_eq!(
            upload_error(StatusCode::INSUFFICIENT_STORAGE, b"zu wenig Speicher\n"),
            "zu wenig Speicher"
        );
        assert_eq!(upload_error(StatusCode::UNAUTHORIZED, b""), WRONG_KEY);
        assert_eq!(download_error(StatusCode::NOT_FOUND, b""), FILE_MISSING);
        assert_eq!(download_error(StatusCode::UNAUTHORIZED, b""), WRONG_KEY);
    }
}
