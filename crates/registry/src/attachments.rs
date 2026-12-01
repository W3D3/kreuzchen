//! Staged attachment uploads in `<data>/uploads/`: `<id>.part` while streaming, then `<id>.bin`
//! plus `<id>.json` (the metadata; its presence marks a finished upload). Creating a ticket moves
//! the `.bin` files into `tickets/<ticket>/attachments/`. File names and contents are user data:
//! they are stored and served, never logged.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use argon2::password_hash::rand_core::{OsRng, RngCore};
use axum::body::Body;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use http_body_util::BodyExt;
use kreuzchen_engine::attachment::{self, MAX_FILE, SNIFF_LEN};
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;

use crate::config::write_atomic;
use crate::tickets::{Attachment, Fail};

/// Free space kept on the data volume by default; uploads that would eat into it are refused.
pub const MIN_FREE: u64 = 1024 * 1024 * 1024;
/// A staged upload not used by a ticket within this time is deleted.
const KEEP: Duration = Duration::from_secs(24 * 3600);
/// A `.part` (or `.bin` without metadata) this old belongs to an upload that died.
const STALE: Duration = Duration::from_secs(3600);

/// A finished upload, waiting for its ticket.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct Staged {
    pub id: String,
    pub practice: String,
    /// Display name, already cleaned (`attachment::clean_name`).
    pub name: String,
    pub size: u64,
    #[serde(rename = "type")]
    pub mime: String,
    /// Unix nanoseconds: orders a practice's uploads for eviction (seconds tie within a burst).
    pub created_ns: u64,
}

pub(crate) fn fail(status: StatusCode, msg: impl Into<String>) -> Fail {
    (status, msg.into())
}

fn internal(e: impl ToString) -> Fail {
    fail(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

fn now_ns() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
}

/// 32 random hex digits; the only part of a client-visible upload id that touches the disk.
fn new_id() -> String {
    let mut b = [0u8; 16];
    OsRng.fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Whether `id` is a well-formed upload id (so it is safe in a path).
pub(crate) fn valid_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// Bytes available to the server on the volume holding `dir`; `None` where unknown.
#[cfg(unix)]
#[allow(clippy::useless_conversion)] // the statvfs fields are 32-bit on some targets
pub(crate) fn free_bytes(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    // SAFETY: `c` is a valid NUL-terminated path and `s` a properly sized out-parameter.
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(c.as_ptr(), &mut s) } == 0)
        .then(|| u64::from(s.f_bavail).saturating_mul(u64::from(s.f_frsize)))
}

#[cfg(not(unix))]
pub(crate) fn free_bytes(_: &Path) -> Option<u64> {
    None
}

/// Refuses (507) when writing `incoming` bytes would leave less than `min_free` free.
pub(crate) fn check_space(free: Option<u64>, incoming: u64, min_free: u64) -> Result<(), Fail> {
    match free {
        Some(f) if f < incoming.saturating_add(min_free) => Err(fail(
            StatusCode::INSUFFICIENT_STORAGE,
            "Der Bibliotheksserver hat zu wenig freien Speicher für Anhänge – bitte später erneut versuchen oder den Betreiber informieren",
        )),
        _ => Ok(()),
    }
}

pub(crate) struct Staging {
    pub dir: PathBuf,
}

impl Staging {
    fn path(&self, id: &str, ext: &str) -> PathBuf {
        self.dir.join(format!("{id}.{ext}"))
    }

    /// A finished upload by id, if it exists and has its data file.
    pub fn get(&self, id: &str) -> Option<Staged> {
        if !valid_id(id) || !self.path(id, "bin").is_file() {
            return None;
        }
        serde_json::from_slice(&fs::read(self.path(id, "json")).ok()?).ok()
    }

    /// Every finished upload of `practice`, oldest first.
    pub fn of(&self, practice: &str) -> Vec<Staged> {
        let mut out: Vec<Staged> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .filter_map(|e| self.get(e.file_name().to_str()?.strip_suffix(".json")?))
            .filter(|s| s.practice == practice)
            .collect();
        out.sort_by_key(|s| s.created_ns);
        out
    }

    pub fn remove(&self, id: &str) {
        for ext in ["bin", "json", "part"] {
            let _ = fs::remove_file(self.path(id, ext));
        }
    }

    /// The data file, to be moved into a ticket.
    pub fn data(&self, id: &str) -> PathBuf {
        self.path(id, "bin")
    }

    /// Deletes uploads older than a day and leftovers of uploads that died (`.part`, `.bin`
    /// without metadata, metadata without `.bin`). Safe while uploads run: those are younger.
    pub fn sweep(&self) {
        let Ok(rd) = fs::read_dir(&self.dir) else {
            return;
        };
        let now = SystemTime::now();
        for e in rd.filter_map(|e| e.ok()) {
            let name = e.file_name();
            let Some((id, ext)) = name.to_str().and_then(|n| n.split_once('.')) else {
                continue;
            };
            let age = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| now.duration_since(m).ok())
                .unwrap_or_default();
            let dead = match ext {
                "json" => age > KEEP || !self.path(id, "bin").exists(),
                "bin" => age > KEEP || (age > STALE && !self.path(id, "json").exists()),
                "part" | "json.tmp" => age > STALE,
                _ => false,
            };
            if dead {
                let _ = fs::remove_file(e.path());
            }
        }
    }

    /// Streams `body` to disk as one upload: refuses anything over `MAX_FILE` (413) or not a
    /// PDF/JPEG/PNG/HEIC by its first bytes (415). Nothing is left behind on failure.
    pub async fn receive(&self, practice: &str, name: &str, body: Body) -> Result<Staged, Fail> {
        fs::create_dir_all(&self.dir).map_err(internal)?;
        let id = new_id();
        let part = self.path(&id, "part");
        let result = self.stream(&part, body).await;
        let (size, kind) = match result {
            Ok(v) => v,
            Err(e) => {
                let _ = fs::remove_file(&part);
                return Err(e);
            }
        };
        let staged = Staged {
            id: id.clone(),
            practice: practice.to_owned(),
            name: attachment::clean_name(name, kind),
            size,
            mime: kind.mime.to_owned(),
            created_ns: now_ns(),
        };
        let done = fs::rename(&part, self.path(&id, "bin"))
            .map_err(internal)
            .and_then(|()| serde_json::to_vec(&staged).map_err(internal))
            .and_then(|json| write_atomic(&self.path(&id, "json"), &json).map_err(internal));
        if let Err(e) = done {
            self.remove(&id);
            return Err(e);
        }
        Ok(staged)
    }

    async fn stream(&self, part: &Path, mut body: Body) -> Result<(u64, attachment::Kind), Fail> {
        let too_big = || {
            fail(
                StatusCode::PAYLOAD_TOO_LARGE,
                format!("Datei zu groß: höchstens {} MB", MAX_FILE / 1024 / 1024),
            )
        };
        let mut f = tokio::fs::File::create(part).await.map_err(internal)?;
        let mut head = Vec::with_capacity(SNIFF_LEN);
        let mut kind = None;
        let mut size: u64 = 0;
        while let Some(frame) = body.frame().await {
            let frame =
                frame.map_err(|_| fail(StatusCode::BAD_REQUEST, "Übertragung abgebrochen"))?;
            let Ok(chunk) = frame.into_data() else {
                continue;
            };
            size += chunk.len() as u64;
            if size > MAX_FILE {
                return Err(too_big());
            }
            if kind.is_none() {
                head.extend_from_slice(&chunk[..chunk.len().min(SNIFF_LEN - head.len())]);
                if head.len() == SNIFF_LEN {
                    kind = Some(attachment::sniff(&head).ok_or_else(unsupported)?);
                }
            }
            f.write_all(&chunk).await.map_err(internal)?;
        }
        // Files shorter than SNIFF_LEN: decide on what there is.
        let kind = match kind {
            Some(k) => k,
            None => attachment::sniff(&head).ok_or_else(unsupported)?,
        };
        f.sync_all().await.map_err(internal)?;
        Ok((size, kind))
    }
}

fn unsupported() -> Fail {
    fail(
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        "Dateityp nicht erlaubt: nur PDF, JPEG, PNG oder HEIC",
    )
}

/// The file as a download: its stored type, `nosniff`, and `Content-Disposition: attachment`.
// shortcut: reads the whole file (≤ MAX_FILE) into memory; stream it if limits grow.
pub(crate) async fn serve(a: &Attachment, path: &Path) -> Result<Response, Fail> {
    let bytes = tokio::fs::read(path).await.map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => fail(StatusCode::NOT_FOUND, ""),
        _ => internal(e),
    })?;
    Ok((
        [
            (header::CONTENT_TYPE, a.mime.clone()),
            (header::CONTENT_DISPOSITION, content_disposition(&a.name)),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
        ],
        bytes,
    )
        .into_response())
}

/// `attachment; filename="<ascii>"; filename*=UTF-8''<percent-encoded>` (RFC 6266).
pub(crate) fn content_disposition(name: &str) -> String {
    let ascii: String = name
        .chars()
        .map(|c| match c {
            ' '..='~' if c != '"' && c != '\\' => c,
            _ => '_',
        })
        .collect();
    let encoded: String = name
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect();
    format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_check() {
        assert!(check_space(None, 10, 100).is_ok());
        assert!(check_space(Some(110), 10, 100).is_ok());
        let (s, _) = check_space(Some(109), 10, 100).unwrap_err();
        assert_eq!(s, StatusCode::INSUFFICIENT_STORAGE);
    }

    #[test]
    fn disposition_is_safe() {
        assert_eq!(
            content_disposition("Bögen \"1\".pdf"),
            "attachment; filename=\"B_gen _1_.pdf\"; filename*=UTF-8''B%C3%B6gen%20%221%22.pdf"
        );
    }

    #[test]
    fn ids() {
        assert!(valid_id(&new_id()));
        for bad in ["", "../x", &"A".repeat(32), &"0".repeat(31)] {
            assert!(!valid_id(bad), "{bad}");
        }
    }
}
