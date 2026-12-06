//! Small HTML helpers for the providers scraped directly (AnimeHeaven, Oploverz).

/// Text between the first `start` and the next `end` after it.
pub(crate) fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let rest = &s[s.find(start)? + start.len()..];
    Some(&rest[..rest.find(end)?])
}

/// Value of attribute `name` in a tag, quoted with ' or ".
pub(crate) fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let rest = &tag[tag.find(&format!(" {name}="))? + name.len() + 2..];
    let q = rest.chars().next().filter(|c| *c == '\'' || *c == '"')?;
    let rest = &rest[1..];
    Some(&rest[..rest.find(q)?])
}

pub(crate) fn decode(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').filter(|e| *e <= 8);
        let ch = end.and_then(|e| match &rest[1..e] {
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "lt" => Some('<'),
            "gt" => Some('>'),
            n => n.strip_prefix('#').and_then(|d| d.parse().ok()).and_then(char::from_u32),
        });
        match (ch, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Visible text of an HTML fragment, whitespace collapsed.
pub(crate) fn text(html: &str) -> String {
    let mut s = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => s.push(c),
            _ => {}
        }
    }
    decode(s.split_whitespace().collect::<Vec<_>>().join(" ").as_str())
}

/// Standard base64 (as in `<option value=...>` mirror lists), decoded to text.
pub(crate) fn base64(s: &str) -> Option<String> {
    let (mut bits, mut n, mut out) = (0u32, 0, Vec::new());
    for c in s.trim().bytes().take_while(|c| *c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = ((bits << 6) | u32::from(v)) & 0xffff;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_base64_and_entities() {
        assert_eq!(base64("PGlmcmFtZSBzcmM9Imh0dHBzOi8vYS5iIj4=").as_deref(), Some("<iframe src=\"https://a.b\">"));
        assert_eq!(base64("YWJj").as_deref(), Some("abc"));
        assert_eq!(base64("not base64!"), None);
        assert_eq!(text("<b>Demons&#8217; Crest</b>  &amp; co"), "Demons\u{2019} Crest & co");
    }
}
