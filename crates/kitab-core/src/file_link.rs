// SPDX-License-Identifier: AGPL-3.0-or-later

//! Links from one document to another file next to it: a PDF's GoToR or
//! Launch action (`file:other.pdf#page=3` once MuPDF has read it), or a URI
//! action that is only a relative path (`other.pdf`, `../b/c.pdf#page=2`).

/// The file a link points at, and the 0-based page in it when the link
/// names one: `None` when `uri` is a web or mail address (any scheme other
/// than `file:`), points inside the same document (`#…`), or names a file on
/// another computer (`\\server\share`, `//server/share`), which Kitab never
/// reaches for (opening one sends the user's sign-in on Windows).
pub fn file_link(uri: &str) -> Option<(String, Option<u32>)> {
    let uri = uri.trim();
    let (path, fragment) = match uri.split_once('#') {
        Some((p, f)) => (p, Some(f)),
        None => (uri, None),
    };
    let lower = path.to_ascii_lowercase();
    let path = if lower.starts_with("file://") {
        // file:///home/a.pdf and file:///C:/a.pdf are absolute. MuPDF puts
        // `file://` before a URI action's relative path (`file://notes/a.pdf`),
        // so the rest is relative: never a computer's name.
        let rest = &path[7..];
        let rest = match rest.strip_prefix("localhost") {
            Some(r) if r.starts_with('/') => r,
            _ => rest,
        };
        match rest.strip_prefix('/') {
            Some(r) if has_drive(r) => r,
            _ => rest,
        }
    } else if lower.starts_with("file:") {
        &path[5..]
    } else if has_scheme(path) {
        return None;
    } else {
        path
    };
    let path = percent_decode(path);
    let sep = |c: char| c == '/' || c == '\\';
    let mut lead = path.chars();
    if path.is_empty() || lead.next().is_some_and(sep) && lead.next().is_some_and(sep) {
        return None;
    }
    Some((path, fragment.and_then(page_of)))
}

/// Starts like `C:` (a Windows drive, not a scheme).
fn has_drive(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && (b.len() == 2 || b[2] == b'/' || b[2] == b'\\')
}

/// Starts with a URI scheme (`https:`, `mailto:`, `javascript:`…): a letter,
/// then letters, digits, `+`, `-` or `.`, then `:`. One letter is a drive.
fn has_scheme(s: &str) -> bool {
    let Some(colon) = s.find(':') else {
        return false;
    };
    let scheme = &s[..colon];
    scheme.len() > 1
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// The 0-based page of a `page=N` (1-based) in a fragment such as
/// `page=3&view=FitH,500`.
fn page_of(fragment: &str) -> Option<u32> {
    fragment
        .split('&')
        .find_map(|kv| kv.strip_prefix("page="))
        .and_then(|n| n.trim().parse::<u32>().ok())
        .and_then(|n| n.checked_sub(1))
}

/// `%20` and the like back to their characters (UTF-8); a stray `%` stays.
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::file_link;

    fn link(uri: &str) -> Option<(String, Option<u32>)> {
        file_link(uri)
    }

    #[test]
    fn relative_paths_with_and_without_a_page() {
        assert_eq!(link("other.pdf"), Some(("other.pdf".into(), None)));
        assert_eq!(
            link("file:other.pdf#page=3"),
            Some(("other.pdf".into(), Some(2)))
        );
        assert_eq!(
            link("file:../b/two%20words.pdf#page=1&view=FitH,500"),
            Some(("../b/two words.pdf".into(), Some(0)))
        );
        assert_eq!(
            link("sub\\c.pdf#nameddest=intro"),
            Some(("sub\\c.pdf".into(), None))
        );
        assert_eq!(link("file:a.pdf#page=0"), Some(("a.pdf".into(), None)));
        // A URI action's relative path, as MuPDF gives it.
        assert_eq!(
            link("file://notes/c.pdf#page=3"),
            Some(("notes/c.pdf".into(), Some(2)))
        );
        assert_eq!(link("file://../c.pdf"), Some(("../c.pdf".into(), None)));
    }

    #[test]
    fn absolute_paths() {
        assert_eq!(
            link("file:///home/me/a.pdf"),
            Some(("/home/me/a.pdf".into(), None))
        );
        assert_eq!(
            link("file:///C:/Docs/a.pdf#page=2"),
            Some(("C:/Docs/a.pdf".into(), Some(1)))
        );
        assert_eq!(
            link("file://localhost/home/a.pdf"),
            Some(("/home/a.pdf".into(), None))
        );
        assert_eq!(
            link("C:\\Docs\\a.pdf"),
            Some(("C:\\Docs\\a.pdf".into(), None))
        );
    }

    #[test]
    fn web_links_and_links_inside_the_document_are_not_files() {
        for uri in [
            "https://kitab.t21.dev/a.pdf",
            "mailto:someone@example.com",
            "javascript:alert(1)",
            "ms-settings:",
            "#page=3",
            "#nameddest=x",
            "",
            "file:",
        ] {
            assert_eq!(link(uri), None, "{uri}");
        }
    }

    #[test]
    fn files_on_other_computers_are_not_followed() {
        for uri in [
            "\\\\server\\share\\a.pdf",
            "//server/share/a.pdf",
            "/\\server\\share\\a.pdf",
            "file:////server/share/a.pdf",
            "file://%2F%2Fserver/share/a.pdf",
            "file:%5C%5Cserver%5Cshare%5Ca.pdf",
        ] {
            assert_eq!(link(uri), None, "{uri}");
        }
    }
}
