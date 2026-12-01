//! Support tickets from practices: one JSON file per ticket in `<data>/tickets/`.
//! Message bodies and emails are user text: they are stored and served, never logged.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use kreuzchen_engine::attachment::{self, MAX_FILES, MAX_TOTAL};

use crate::attachments::{self, Staged, Staging};
use crate::config::{safe_id, write_atomic};

/// Largest accepted ticket request body.
pub const MAX_BODY: usize = 64 * 1024;
/// Tickets one practice may send per hour; replies have their own budget of the same size.
pub const PER_HOUR: usize = 10;
/// Attachment uploads one practice may start per hour (a few full requests with retries).
pub const UPLOADS_PER_HOUR: usize = 60;
const SUBJECT: usize = 200;
const MESSAGE: usize = 10_000;
const NOTE: usize = 10_000;
const META: usize = 200;

pub(crate) type Fail = (StatusCode, String);

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Question,
    Bug,
    Feedback,
    Wish,
    /// A new questionnaire to add; `subject` is its name, files come as attachments.
    #[serde(rename = "questionnaire_request")]
    QuestionnaireRequest,
}

/// A file attached to a ticket, stored as `tickets/<ticket>/attachments/<id>.<ext>`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Attachment {
    /// Counts from 1 within the ticket.
    pub id: u64,
    /// Display name only (cleaned); never used as a path.
    pub name: String,
    pub size: u64,
    /// MIME type from the file's content.
    #[serde(rename = "type")]
    pub mime: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Open,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Author {
    Practice,
    Admin,
}

/// One message in a ticket's thread after the first; `id` counts from 1 within the ticket.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Reply {
    pub id: u64,
    pub author: Author,
    /// UTC, RFC 3339.
    pub created_at: String,
    pub message: String,
}

/// A reply as sent by a practice or an admin.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewReply {
    pub message: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct QRef {
    pub id: String,
    pub title: String,
    pub version: String,
    pub hash: String,
}

/// What a practice sends. Closed: anything else (answers, results, ids) is rejected.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NewTicket {
    #[serde(rename = "type")]
    pub kind: Kind,
    pub subject: String,
    pub message: String,
    #[serde(default)]
    pub reply_email: Option<String>,
    #[serde(default)]
    pub questionnaire: Option<QRef>,
    pub app_version: String,
    pub os: String,
    /// Ids of this practice's finished uploads (`POST /v1/uploads`), in order.
    #[serde(default)]
    pub attachments: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Ticket {
    pub id: u64,
    /// UTC, RFC 3339.
    pub created_at: String,
    pub practice: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub subject: String,
    pub message: String,
    pub reply_email: Option<String>,
    pub questionnaire: Option<QRef>,
    pub app_version: String,
    pub os: String,
    pub status: Status,
    /// Internal to the admins; practices never see it.
    pub admin_note: String,
    /// Oldest first. Absent in tickets stored before replies existed.
    #[serde(default)]
    pub replies: Vec<Reply>,
    /// Absent in tickets stored before attachments existed.
    #[serde(default)]
    pub attachments: Vec<Attachment>,
}

/// An admin's change to a ticket; absent fields stay as they are.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Patch {
    pub status: Option<Status>,
    pub admin_note: Option<String>,
}

/// Per-practice send times for the rate limits.
#[derive(Default)]
struct Sent {
    tickets: HashMap<String, Vec<Instant>>,
    replies: HashMap<String, Vec<Instant>>,
    uploads: HashMap<String, Vec<Instant>>,
}

pub(crate) struct Tickets {
    dir: PathBuf,
    data: PathBuf,
    staging: Staging,
    /// Free space uploads must leave on the data volume.
    min_free: u64,
    /// Held for each whole read-modify-write, so ticket writes never interleave.
    lock: Mutex<Sent>,
}

/// Errs once `times` holds `max` sends within the last hour.
fn rate_limit(times: &mut Vec<Instant>, now: Instant, max: usize) -> Result<(), Fail> {
    times.retain(|t| now.duration_since(*t) < Duration::from_secs(3600));
    if times.len() >= max {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            "Zu viele Anfragen – bitte später erneut versuchen".into(),
        ));
    }
    Ok(())
}

fn bad(msg: impl Into<String>) -> Fail {
    (StatusCode::BAD_REQUEST, msg.into())
}

fn internal(e: impl ToString) -> Fail {
    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

/// Errors name the field, never its content.
fn check_len(field: &str, s: &str, max: usize) -> Result<(), Fail> {
    let n = s.chars().count();
    if n == 0 || n > max {
        return Err(bad(format!("{field}: 1–{max} Zeichen erlaubt")));
    }
    Ok(())
}

fn check_line(field: &str, s: &str, max: usize) -> Result<(), Fail> {
    check_len(field, s, max)?;
    if s.chars().any(char::is_control) {
        return Err(bad(format!("{field}: Steuerzeichen nicht erlaubt")));
    }
    Ok(())
}

fn valid_email(e: &str) -> bool {
    e.len() <= 254
        && !e.chars().any(|c| c.is_whitespace() || c.is_control())
        && e.split_once('@')
            .is_some_and(|(l, d)| !l.is_empty() && d.contains('.') && !d.contains('@'))
}

/// Trims and validates; an empty reply email becomes `None`.
fn normalize(mut t: NewTicket) -> Result<NewTicket, Fail> {
    t.subject = t.subject.trim().to_owned();
    t.message = t.message.trim().to_owned();
    check_line("subject", &t.subject, SUBJECT)?;
    check_len("message", &t.message, MESSAGE)?;
    check_line("app_version", &t.app_version, META)?;
    check_line("os", &t.os, META)?;
    t.reply_email = t
        .reply_email
        .map(|e| e.trim().to_owned())
        .filter(|e| !e.is_empty());
    if t.reply_email.as_deref().is_some_and(|e| !valid_email(e)) {
        return Err(bad("reply_email: keine gültige E-Mail-Adresse"));
    }
    if let Some(q) = &t.questionnaire {
        if !safe_id(&q.id) || q.id.len() > META {
            return Err(bad("questionnaire.id: ungültig"));
        }
        check_line("questionnaire.title", &q.title, META)?;
        check_line("questionnaire.version", &q.version, META)?;
        check_line("questionnaire.hash", &q.hash, META)?;
    }
    Ok(t)
}

impl Tickets {
    /// Also clears what crashed uploads and ticket creations left behind.
    pub fn new(data: &Path, min_free: u64) -> Self {
        let t = Self {
            dir: data.join("tickets"),
            data: data.to_owned(),
            staging: Staging {
                dir: data.join("uploads"),
            },
            min_free,
            lock: Mutex::default(),
        };
        t.staging.sweep();
        t.remove_orphans();
        t
    }

    fn path(&self, id: u64) -> PathBuf {
        self.dir.join(format!("{id:06}.json"))
    }

    /// `tickets/000012/`: the ticket's attachments live in its `attachments/`.
    fn files(&self, id: u64) -> PathBuf {
        self.dir.join(format!("{id:06}"))
    }

    fn attachment_path(&self, id: u64, a: &Attachment) -> PathBuf {
        let ext = attachment::by_mime(&a.mime).map_or("bin", |k| k.exts[0]);
        self.files(id)
            .join("attachments")
            .join(format!("{}.{ext}", a.id))
    }

    /// Ticket folders without a ticket file: a creation that died before its commit.
    fn remove_orphans(&self) {
        for e in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let id = e.file_name().to_str().and_then(|n| n.parse::<u64>().ok());
            if let Some(id) = id.filter(|id| !self.path(*id).exists()) {
                let _ = fs::remove_dir_all(self.files(id));
            }
        }
    }

    /// Stores one upload for a later ticket of `practice`. Checks the hourly budget and the free
    /// space first, and makes room by dropping the practice's oldest unused uploads, so an
    /// abandoned attempt never blocks the next one.
    pub async fn upload(
        &self,
        practice: &str,
        name: &str,
        length: Option<u64>,
        body: axum::body::Body,
    ) -> Result<Staged, Fail> {
        let incoming = length.unwrap_or(attachment::MAX_FILE);
        if incoming > attachment::MAX_FILE {
            return Err(attachments::fail(
                StatusCode::PAYLOAD_TOO_LARGE,
                format!(
                    "Datei zu groß: höchstens {} MB",
                    attachment::MAX_FILE / 1024 / 1024
                ),
            ));
        }
        {
            let mut sent = self.lock.lock().await;
            let times = sent.uploads.entry(practice.to_owned()).or_default();
            let now = Instant::now();
            rate_limit(times, now, UPLOADS_PER_HOUR)?;
            self.staging.sweep();
            attachments::check_space(attachments::free_bytes(&self.data), incoming, self.min_free)?;
            let mut pending = self.staging.of(practice);
            while !pending.is_empty()
                && (pending.len() >= MAX_FILES
                    || pending.iter().map(|s| s.size).sum::<u64>() + incoming > MAX_TOTAL)
            {
                self.staging.remove(&pending.remove(0).id);
            }
            times.push(now);
        }
        self.staging.receive(practice, name, body).await
    }

    /// Moves the named uploads of `practice` into ticket `id`'s folder; on failure puts back what
    /// it moved and removes the folder.
    fn attach(&self, id: u64, practice: &str, ids: &[String]) -> Result<Vec<Attachment>, Fail> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        if ids.len() > MAX_FILES {
            return Err(bad(format!("attachments: höchstens {MAX_FILES} Dateien")));
        }
        let mut staged = Vec::new();
        for (i, sid) in ids.iter().enumerate() {
            match self.staging.get(sid).filter(|s| s.practice == practice) {
                Some(s) if !staged.iter().any(|x: &Staged| x.id == s.id) => staged.push(s),
                Some(_) => return Err(bad("attachments: Datei doppelt angegeben")),
                None => {
                    return Err(bad(format!(
                    "attachments[{i}]: Datei nicht gefunden oder abgelaufen – bitte erneut senden"
                )))
                }
            }
        }
        if staged.iter().map(|s| s.size).sum::<u64>() > MAX_TOTAL {
            return Err((
                StatusCode::PAYLOAD_TOO_LARGE,
                format!(
                    "attachments: zusammen höchstens {} MB",
                    MAX_TOTAL / 1024 / 1024
                ),
            ));
        }
        let list: Vec<Attachment> = staged
            .iter()
            .zip(1..)
            .map(|(s, n)| Attachment {
                id: n,
                name: s.name.clone(),
                size: s.size,
                mime: s.mime.clone(),
            })
            .collect();
        let folder = self.files(id);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("attachments")).map_err(internal)?;
        let mut moved = Vec::new();
        for (s, a) in staged.iter().zip(&list) {
            let (from, to) = (self.staging.data(&s.id), self.attachment_path(id, a));
            if let Err(e) = fs::rename(&from, &to) {
                for (from, to) in moved {
                    let _ = fs::rename(to, from);
                }
                let _ = fs::remove_dir_all(&folder);
                return Err(internal(e));
            }
            moved.push((from, to));
        }
        Ok(list)
    }

    /// Undoes `attach` after a failed commit: the uploads go back to staging.
    fn detach(&self, id: u64, staged_ids: &[String], list: &[Attachment]) {
        for (sid, a) in staged_ids.iter().zip(list) {
            let _ = fs::rename(self.attachment_path(id, a), self.staging.data(sid));
        }
        let _ = fs::remove_dir_all(self.files(id));
    }

    /// Ticket `id`'s attachment `n` and its file. `practice` is `Some` for a practice: only its
    /// own tickets, anything else is 404.
    pub async fn attachment(
        &self,
        id: u64,
        n: u64,
        practice: Option<&str>,
    ) -> Result<(Attachment, PathBuf), Fail> {
        let _w = self.lock.lock().await;
        let t = self.read(id)?;
        if practice.is_some_and(|p| p != t.practice) {
            return Err((StatusCode::NOT_FOUND, String::new()));
        }
        let a = t
            .attachments
            .into_iter()
            .find(|a| a.id == n)
            .ok_or((StatusCode::NOT_FOUND, String::new()))?;
        let path = self.attachment_path(id, &a);
        Ok((a, path))
    }

    fn ids(&self) -> Result<Vec<u64>, Fail> {
        let rd = match fs::read_dir(&self.dir) {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(internal(e)),
        };
        Ok(rd
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                e.file_name()
                    .to_str()?
                    .strip_suffix(".json")?
                    .parse::<u64>()
                    .ok()
            })
            .collect())
    }

    fn read(&self, id: u64) -> Result<Ticket, Fail> {
        let bytes = fs::read(self.path(id)).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => (StatusCode::NOT_FOUND, String::new()),
            _ => internal(e),
        })?;
        serde_json::from_slice(&bytes).map_err(|e| internal(format!("Ticket {id}: {e}")))
    }

    fn write(&self, t: &Ticket) -> Result<(), Fail> {
        fs::create_dir_all(&self.dir).map_err(internal)?;
        let json = serde_json::to_vec_pretty(t).map_err(internal)?;
        write_atomic(&self.path(t.id), &json).map_err(internal)
    }

    pub async fn create(&self, practice: &str, new: NewTicket) -> Result<Ticket, Fail> {
        let new = normalize(new)?;
        let mut sent = self.lock.lock().await;
        let now = Instant::now();
        let times = sent.tickets.entry(practice.to_owned()).or_default();
        rate_limit(times, now, PER_HOUR)?;
        let id = self.ids()?.into_iter().max().unwrap_or(0) + 1;
        let files = self.attach(id, practice, &new.attachments)?;
        let t = Ticket {
            id,
            created_at: rfc3339(SystemTime::now()),
            practice: practice.to_owned(),
            kind: new.kind,
            subject: new.subject,
            message: new.message,
            reply_email: new.reply_email,
            questionnaire: new.questionnaire,
            app_version: new.app_version,
            os: new.os,
            status: Status::Open,
            admin_note: String::new(),
            replies: Vec::new(),
            attachments: files,
        };
        // The ticket file is the commit: without it the moved files go back to staging.
        if let Err(e) = self.write(&t) {
            self.detach(id, &new.attachments, &t.attachments);
            return Err(e);
        }
        for sid in &new.attachments {
            self.staging.remove(sid);
        }
        times.push(now);
        Ok(t)
    }

    /// Every ticket, newest first; a file that does not parse is skipped (named in the log).
    pub async fn list(&self) -> Result<Vec<Ticket>, Fail> {
        let _w = self.lock.lock().await;
        let mut out: Vec<Ticket> = self
            .ids()?
            .into_iter()
            .filter_map(|id| {
                self.read(id)
                    .inspect_err(|_| eprintln!("tickets: {id:06}.json nicht lesbar, übersprungen"))
                    .ok()
            })
            .collect();
        out.sort_by_key(|t| std::cmp::Reverse(t.id));
        Ok(out)
    }

    pub async fn update(&self, id: u64, patch: Patch) -> Result<Ticket, Fail> {
        if let Some(n) = &patch.admin_note {
            if n.chars().count() > NOTE {
                return Err(bad(format!("admin_note: höchstens {NOTE} Zeichen")));
            }
        }
        let _w = self.lock.lock().await;
        let mut t = self.read(id)?;
        if let Some(s) = patch.status {
            t.status = s;
        }
        if let Some(n) = patch.admin_note {
            t.admin_note = n;
        }
        self.write(&t)?;
        Ok(t)
    }

    /// Appends a reply. `practice` is `Some` for a practice: it may answer only its own tickets
    /// (any other id is 404, as if it did not exist), is rate-limited, and its reply re-opens a
    /// done ticket. An admin reply leaves the status as it is.
    pub async fn reply(
        &self,
        id: u64,
        practice: Option<&str>,
        new: NewReply,
    ) -> Result<Ticket, Fail> {
        let message = new.message.trim().to_owned();
        check_len("message", &message, MESSAGE)?;
        let mut sent = self.lock.lock().await;
        let mut t = self.read(id)?;
        let now = Instant::now();
        let author = match practice {
            Some(p) if p != t.practice => return Err((StatusCode::NOT_FOUND, String::new())),
            Some(p) => {
                rate_limit(sent.replies.entry(p.to_owned()).or_default(), now, PER_HOUR)?;
                t.status = Status::Open;
                Author::Practice
            }
            None => Author::Admin,
        };
        t.replies.push(Reply {
            id: t.replies.last().map_or(0, |r| r.id) + 1,
            author,
            created_at: rfc3339(SystemTime::now()),
            message,
        });
        self.write(&t)?;
        if let Some(p) = practice {
            sent.replies.entry(p.to_owned()).or_default().push(now);
        }
        Ok(t)
    }
}

/// `YYYY-MM-DDTHH:MM:SSZ` (civil-from-days, H. Hinnant); avoids a date crate for one timestamp.
fn rfc3339(at: SystemTime) -> String {
    let secs = at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem / 60 % 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc3339_dates() {
        let at = |s| rfc3339(UNIX_EPOCH + Duration::from_secs(s));
        assert_eq!(at(0), "1970-01-01T00:00:00Z");
        assert_eq!(at(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(at(1_767_225_599), "2025-12-31T23:59:59Z");
        assert_eq!(at(1_767_225_600), "2026-01-01T00:00:00Z");
    }

    #[test]
    fn emails() {
        assert!(valid_email("a@b.at"));
        for e in ["a", "@b.at", "a@b", "a b@c.at", "a@b@c.at"] {
            assert!(!valid_email(e), "{e}");
        }
    }
}
