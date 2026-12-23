//! lib/playlist-links.js: a pasted YouTube playlist link to its id.

const HOSTS: [&str; 5] =
    ["youtube.com", "www.youtube.com", "m.youtube.com", "music.youtube.com", "youtu.be"];

fn hex(b: Option<&u8>) -> Option<u8> {
    b.and_then(|b| (*b as char).to_digit(16)).map(|d| d as u8)
}
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if let (b'%', Some(h), Some(l)) = (b[i], hex(b.get(i + 1)), hex(b.get(i + 2))) {
            out.push(h * 16 + l);
            i += 3;
        } else {
            out.push(if b[i] == b'+' { b' ' } else { b[i] });
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `None` when this is no link at all, only words; an error says what is wrong with the link.
pub fn playlist(input: &str) -> Option<Result<String, &'static str>> {
    let s = input.trim();
    if s.contains(char::is_whitespace) || s.len() > 4096 {
        return None;
    }
    let rest = match s.split_once("://") {
        Some((scheme, r))
            if scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http") =>
        {
            r
        }
        Some(_) => return None,
        None => s,
    };
    let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, tail) = rest.split_at(cut);
    let host = host.split(':').next().unwrap_or_default().to_lowercase();
    if !HOSTS.contains(&host.as_str()) {
        return s
            .contains("://")
            .then_some(Err("Only YouTube and YouTube Music playlist links are supported."));
    }
    let tail = tail.split('#').next().unwrap_or_default();
    let (path, query) = tail.split_once('?').unwrap_or((tail, ""));
    let mut lists: Vec<String> = query
        .split('&')
        .filter_map(|p| p.split_once('='))
        .filter(|(k, _)| decode(k) == "list")
        .map(|(_, v)| decode(v))
        .collect();
    lists.dedup();
    let mut segs = path.split('/').filter(|s| !s.is_empty());
    let raw = match (lists.len(), segs.next(), segs.next()) {
        (1, ..) => lists.remove(0),
        (0, Some("browse"), Some(b)) if b.starts_with("VL") => b.to_string(),
        (0, Some("browse"), Some(b)) if b.starts_with("MPRE") => return Some(Err("That link is an album, not a playlist.")),
        (0, Some("browse"), Some(b)) if b.starts_with("UC") => return Some(Err("That link is an artist, not a playlist.")),
        (0, ..) => return Some(Err("That link has no playlist \u{2014} paste a playlist or a \u{201c}Share playlist\u{201d} link.")),
        _ => return Some(Err("This link points at more than one playlist.")),
    };
    let id = raw.trim().strip_prefix("VL").unwrap_or(raw.trim());
    let good = !id.is_empty()
        && id.len() <= 256
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    Some(if good {
        Ok(format!("VL{id}"))
    } else {
        Err("That does not look like a valid playlist id.")
    })
}

#[cfg(test)]
mod tests {
    use super::playlist;
    #[test]
    fn links_words_and_mistakes() {
        for s in [
            "https://music.youtube.com/playlist?list=PLab_1-2",
            "youtube.com/watch?v=x&list=PLab_1-2#t",
            "https://music.youtube.com/browse/VLPLab_1-2",
            "http://youtu.be/x?list=PLab%5F1-2",
        ] {
            assert_eq!(playlist(s), Some(Ok("VLPLab_1-2".into())), "{s}");
        }
        for s in ["flume", "never be like you", "", "a.b"] {
            assert_eq!(playlist(s), None, "{s}");
        }
        for s in [
            "https://example.com/x",
            "https://music.youtube.com/browse/MPREb",
            "youtube.com/watch?v=1",
            "youtube.com/a?list=A&list=B",
            "youtube.com/a?list=%3Cb",
        ] {
            assert!(matches!(playlist(s), Some(Err(_))), "{s}");
        }
    }
}
