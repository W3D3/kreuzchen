//! Ticket attachments: the limits and file checks shared by the app and the Bibliothek server.
//! The type comes from the file's first bytes, never from its name.

/// Largest single attachment.
pub const MAX_FILE: u64 = 25 * 1024 * 1024;
/// Most attachments on one ticket.
pub const MAX_FILES: usize = 10;
/// Largest total of one ticket's attachments.
pub const MAX_TOTAL: u64 = 100 * 1024 * 1024;
/// Longest kept file name, in characters.
const NAME: usize = 120;

/// An accepted file type: its MIME type and the extensions that belong to it (first is canonical).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind {
    pub mime: &'static str,
    pub exts: &'static [&'static str],
}

const PDF: Kind = Kind {
    mime: "application/pdf",
    exts: &["pdf"],
};
const JPEG: Kind = Kind {
    mime: "image/jpeg",
    exts: &["jpg", "jpeg"],
};
const PNG: Kind = Kind {
    mime: "image/png",
    exts: &["png"],
};
const HEIC: Kind = Kind {
    mime: "image/heic",
    exts: &["heic", "heif"],
};
const HEIF: Kind = Kind {
    mime: "image/heif",
    exts: &["heif", "heic"],
};

/// The accepted type with this MIME type.
pub fn by_mime(mime: &str) -> Option<Kind> {
    [PDF, JPEG, PNG, HEIC, HEIF]
        .into_iter()
        .find(|k| k.mime == mime)
}

/// Bytes `sniff` needs to decide.
pub const SNIFF_LEN: usize = 12;

/// PDF, JPEG, PNG or HEIC/HEIF by magic bytes; `None` for anything else.
pub fn sniff(head: &[u8]) -> Option<Kind> {
    if head.starts_with(b"%PDF-") {
        return Some(PDF);
    }
    if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(JPEG);
    }
    if head.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(PNG);
    }
    // ISO base media: size(4) "ftyp" major-brand(4).
    if head.len() >= 12 && &head[4..8] == b"ftyp" {
        return match &head[8..12] {
            b"heic" | b"heix" | b"hevc" | b"hevx" | b"heim" | b"heis" => Some(HEIC),
            b"mif1" | b"msf1" | b"heif" => Some(HEIF),
            _ => None,
        };
    }
    None
}

/// A display name from a client-supplied one: the last path component, without control
/// characters, quotes or leading dots, at most 120 characters, ending in an extension of `kind`.
/// Never a path: stored files are named by number.
pub fn clean_name(raw: &str, kind: Kind) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let s: String = base
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '"' | '/' | '\\'))
        .collect();
    let s = s.trim().trim_start_matches('.').trim();
    let ext = kind.exts[0];
    let has_ext = s.rsplit_once('.').is_some_and(|(stem, e)| {
        !stem.is_empty() && kind.exts.contains(&e.to_ascii_lowercase().as_str())
    });
    let stem: String = s.chars().take(NAME - ext.len() - 1).collect();
    match (s.is_empty(), has_ext && s.chars().count() <= NAME) {
        (true, _) => format!("Anhang.{ext}"),
        (false, true) => s.to_owned(),
        (false, false) => format!("{}.{ext}", stem.trim_end()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_by_content() {
        assert_eq!(sniff(b"%PDF-1.7\n").unwrap().mime, "application/pdf");
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]).unwrap().mime, "image/jpeg");
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n\0\0").unwrap().mime, "image/png");
        assert_eq!(sniff(b"\0\0\0\x18ftypheic").unwrap().mime, "image/heic");
        assert_eq!(sniff(b"\0\0\0\x18ftypmif1").unwrap().mime, "image/heif");
        for bad in [
            &b"PK\x03\x04zip"[..],
            b"<html>",
            b"\0\0\0\x18ftypisom",
            b"%PD",
            b"",
        ] {
            assert_eq!(sniff(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn names_are_never_paths() {
        assert_eq!(clean_name("../../etc/passwd", PDF), "passwd.pdf");
        assert_eq!(clean_name("C:\\Users\\x\\Bogen.PDF", PDF), "Bogen.PDF");
        assert_eq!(clean_name("..", PDF), "Anhang.pdf");
        assert_eq!(clean_name(".hidden.pdf", PDF), "hidden.pdf");
        assert_eq!(clean_name("a\nb\"c.jpg", JPEG), "abc.jpg");
        assert_eq!(clean_name("foto.jpeg", JPEG), "foto.jpeg");
        assert_eq!(clean_name("foto.pdf", JPEG), "foto.pdf.jpg");
        assert_eq!(clean_name("IMG_1.HEIC", HEIF), "IMG_1.HEIC");
        let long = clean_name(&"x".repeat(500), PNG);
        assert_eq!(long.chars().count(), NAME);
        assert!(long.ends_with(".png"));
    }
}
