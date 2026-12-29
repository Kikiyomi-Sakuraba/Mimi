//! Offline Google Takeout playlist CSV. Only the explicit video ID/URL column
//! is accepted. Metadata blocks, playlist IDs and unrelated columns are inert.
use super::Batch;

fn key(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace() && *c != '_')
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

struct Columns {
    video: usize,
    id: bool,
    title: Option<usize>,
}

fn columns(record: &[String]) -> Option<Columns> {
    let mut title = None;
    let mut video = None;
    for (i, field) in record.iter().enumerate() {
        match key(field).as_str() {
            "videoid" | "youtubevideoid" | "動画id" => video = Some((i, true)),
            "videourl" | "動画url" => video = Some((i, false)),
            "title" | "videotitle" | "タイトル" | "動画タイトル" => title = Some(i),
            _ => (),
        }
    }
    let (video, id) = video?;
    Some(Columns { video, id, title })
}

pub(super) fn read(text: &str, batch: &mut Batch) {
    let mut header: Option<Columns> = None;
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text
        .trim_start_matches('\u{feff}')
        .chars()
        .chain(['\n'])
        .peekable();
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    field.push('"');
                }
                '"' => quoted = false,
                _ => field.push(c),
            }
            continue;
        }
        if c == '"' && field.is_empty() {
            quoted = true;
            continue;
        }
        if !matches!(c, ',' | '\n' | '\r') {
            field.push(c);
            continue;
        }
        if row.len() >= 128 {
            return;
        }
        row.push(std::mem::take(&mut field));
        if c == ',' {
            continue;
        }
        if c == '\r' && chars.peek() == Some(&'\n') {
            chars.next();
        }
        if let Some(cols) = &header {
            if let Some(value) = row.get(cols.video).map(|s| s.trim()) {
                let name = cols
                    .title
                    .and_then(|k| row.get(k))
                    .map_or("", String::as_str);
                if cols.id {
                    // IDs must occupy the entire field, with no URL syntax.
                    if value.len() == 11
                        && value
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
                    {
                        batch.link(&format!("https://youtu.be/{value}"), name);
                    }
                } else {
                    batch.link(value, name);
                }
            }
        } else {
            header = columns(&row);
        }
        if batch.overflow {
            return;
        }
        row.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn takeout_order_and_quotes_survive_metadata_blocks() {
        let mut b = Batch::default();
        read("\u{feff}Playlist ID,Channel ID,Title,Description\r\nabcdefghij0,44,List,\"a\ntext\"\r\n\r\n\"Video ID\",Time Added,Title\r\n0123_ab-cde,2025-02-01,\"Rain, \"\"night\"\"\"\r\nabcde,2025-02-01,Invalid\r\nabcdefghijk,2025-01-01,雪\r\n0123_ab-cde,2025-02-01,Duplicate",&mut b);
        assert_eq!(b.tracks.len(), 2);
        assert_eq!(b.tracks[0].title(), "Rain, \"night\"");
        assert_eq!(b.tracks[1].title(), "雪");
        assert_eq!(
            b.tracks[0].url(),
            Some("https://www.youtube.com/watch?v=0123_ab-cde")
        );
    }
    #[test]
    fn only_exact_video_columns_become_links() {
        let mut b = Batch::default();
        read("Playlist ID,Notes\nabcdefghijk,https://nico.ms/sm7", &mut b);
        read("Video ID,Title\nabcdefghijk?t=2,Skip\n=BAD,Skip", &mut b);
        read("動画 ID,追加日時\nabcdefghijk,2025-01-01", &mut b);
        read("Video URL,Title\nfile:///C:/x,Skip\nhttp://example.org,Skip\nhttps://nico.ms/sm1?t=7,音",&mut b);
        assert_eq!(b.tracks.len(), 2);
        assert_eq!(b.tracks[1].title(), "音");
        assert_eq!(b.tracks[1].start, 7.);
    }
}
