//! A narrow, inert anchor reader for CF_HTML and local saved pages. No DOM,
//! CSS, script, base URL, image or linked document is evaluated or resolved.
use super::Batch;

fn decode(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((prefix, tail)) = rest.split_once('&') {
        out.push_str(prefix);
        rest = tail;
        let Some(end) = tail.as_bytes().iter().take(12).position(|b| *b == b';') else {
            out.push('&');
            continue;
        };
        let entity = &tail[..end];
        let ch = match entity {
            "amp" | "AMP" => Some('&'),
            "quot" | "QUOT" => Some('"'),
            "apos" => Some('\''),
            "lt" | "LT" => Some('<'),
            "gt" | "GT" => Some('>'),
            "nbsp" => Some(' '),
            _ => entity
                .strip_prefix('#')
                .and_then(|v| {
                    if let Some(hex) = v.strip_prefix(['x', 'X']) {
                        u32::from_str_radix(hex, 16).ok()
                    } else {
                        v.parse().ok()
                    }
                })
                .and_then(char::from_u32),
        };
        if let Some(ch) = ch {
            out.push(ch);
            rest = &tail[end + 1..];
        } else {
            out.push('&');
        }
    }
    out.push_str(rest);
    out
}

fn tag_end(tag: &str) -> Option<usize> {
    let mut quote = None;
    for (i, b) in tag.bytes().enumerate() {
        if quote == Some(b) {
            quote = None;
        } else if quote.is_none() {
            match b {
                b'"' | b'\'' => quote = Some(b),
                b'>' => return Some(i),
                _ => (),
            }
        }
    }
    None
}

#[derive(Default)]
struct Anchor {
    href: String,
    title: String,
    text: String,
}
impl Anchor {
    fn parse(mut attrs: &str) -> Option<Self> {
        let mut anchor = Self::default();
        while !attrs.trim_start().is_empty() {
            attrs = attrs.trim_start();
            let end = attrs
                .find(|c: char| c == '=' || c.is_ascii_whitespace())
                .unwrap_or(attrs.len());
            if end == 0 {
                return None;
            }
            let key = &attrs[..end];
            attrs = attrs[end..].trim_start();
            let Some(value) = attrs.strip_prefix('=') else {
                continue;
            };
            let value = value.trim_start();
            let raw;
            if let Some(quote @ ('\'' | '"')) = value.chars().next() {
                (raw, attrs) = value[1..].split_once(quote)?;
            } else {
                (raw, attrs) = value.split_once(char::is_whitespace).unwrap_or((value, ""));
            }
            if key.eq_ignore_ascii_case("href") {
                if !anchor.href.is_empty() || raw.len() > 65536 {
                    return None;
                }
                let href = decode(raw.trim());
                let host = if href.starts_with("/watch?") {
                    "https://www.youtube.com"
                } else if href.starts_with("/watch/") {
                    "https://www.nicovideo.jp"
                } else if href.starts_with("/video/BV") {
                    "https://www.bilibili.com"
                } else {
                    ""
                };
                anchor.href = format!("{host}{href}");
            } else if key.eq_ignore_ascii_case("title") && raw.len() <= 2048 {
                anchor.title = decode(raw);
            }
        }
        (!anchor.href.is_empty()).then_some(anchor)
    }

    fn add(&self, batch: &mut Batch) {
        let title = if self.title.trim().is_empty() {
            &self.text
        } else {
            &self.title
        };
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        // Thumbnail links often have only a duration, followed by the
        // actual title link. Let that second anchor supply the title.
        let duration =
            title.contains(':') && title.bytes().all(|b| b.is_ascii_digit() || b == b':');
        batch.link(&self.href, if duration { "" } else { &title });
    }
}

pub(super) fn read(mut rest: &str, batch: &mut Batch) {
    let mut anchor: Option<Anchor> = None;
    while let Some((text, after)) = rest.split_once('<') {
        if let Some(a) = anchor.as_mut() {
            if a.text.len() < 1024 && text.len() <= 2048 {
                a.text.push_str(&decode(text));
            }
        }
        if let Some(comment) = after.strip_prefix("!--") {
            let Some((_, tail)) = comment.split_once("-->") else {
                break;
            };
            rest = tail;
            continue;
        }
        let Some(end) = tag_end(after) else { break };
        let tag = &after[..end];
        rest = &after[end + 1..];
        let (name, attrs) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
        if name.eq_ignore_ascii_case("a") || name.eq_ignore_ascii_case("/a") {
            if let Some(a) = anchor.take() {
                a.add(batch);
            }
            if batch.overflow {
                return;
            }
            if name.eq_ignore_ascii_case("a") {
                anchor = Anchor::parse(attrs);
            }
        } else if [
            "script", "style", "textarea", "title", "template", "noscript", "iframe", "xmp",
        ]
        .iter()
        .any(|s| name.eq_ignore_ascii_case(s))
        {
            // Skip raw text as a whole; a quoted '<a ...>' isn't a link.
            loop {
                let Some((_, tail)) = rest.split_once("</") else {
                    return;
                };
                rest = tail;
                if let Some(close) = tail.get(..name.len()) {
                    if close.eq_ignore_ascii_case(name) {
                        if let Some(after) = tail[name.len()..].trim_start().strip_prefix('>') {
                            rest = after;
                            break;
                        }
                    }
                }
            }
        }
    }
    if let Some(a) = anchor {
        a.add(batch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thumbnails_keep_first_position_and_clip_then_receive_title() {
        let mut b = Batch::default();
        read(
            r#"<a href="/watch?v=abcdefghijk&amp;list=PL1&amp;t=42&amp;end=90"><img src="https://nico.ms/sm2">1:02</a>
               <A title="A &amp; B > C" HREF='https://youtu.be/abcdefghijk'>duplicate</A>
               <a href=/watch/sm123><b>雨&#x97f3;</b></a>
               <a href="https://m.bilibili.com/ja/video/BV1xx411c7mD/?p=2&amp;t=62">B</a>"#,
            &mut b,
        );
        assert_eq!(b.tracks.len(), 3);
        assert_eq!(b.tracks[0].title(), "A & B > C");
        assert_eq!((b.tracks[0].start, b.tracks[0].end), (42., 90.));
        assert_eq!(b.tracks[1].title(), "雨音");
        assert_eq!(
            b.tracks[2].url(),
            Some("https://www.bilibili.com/video/BV1xx411c7mD/?p=2")
        );
    }

    #[test]
    fn skips_non_anchor_data_scripts_and_untrusted_destinations() {
        let mut b = Batch::default();
        read(
            r#"<base href="https://bad.example/"><img src=https://nico.ms/sm1>
              <script>var x='<a href="https://nico.ms/sm2">';</script>
              <STYLE><a href="https://nico.ms/sm3"></style>
              <!-- <a href="https://nico.ms/sm4"> -->
              <a data-href="https://nico.ms/sm5">Data</a>
              <a href="https://www.youtube.com.example.net/watch?v=abcdefghijk">fake</a>
              <a href="https://evil@nico.ms/sm6">credentials</a>
              <a href="file:///C:/x.url">no local files</a>
              <a href="javascript:alert('https://nico.ms/sm7')">no JS</a>"#,
            &mut b,
        );
        assert!(b.tracks.is_empty());
    }
}
