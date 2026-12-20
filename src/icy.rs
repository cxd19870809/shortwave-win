//! Remove ICY metadata before the compressed audio reaches the decoder.
use std::io::{self, Read};
use std::sync::Arc;

pub type TrackCallback = Arc<dyn Fn(Option<String>) + Send + Sync>;

/// The bundled FFmpeg reports ICY updates at verbose log level. Drain stderr
/// continuously and cap each line so network-supplied text cannot grow memory.
pub fn read_ffmpeg_metadata(mut reader: impl Read, on_track: TrackCallback) {
    let mut chunk = [0u8; 4096];
    let mut line = Vec::with_capacity(8192);
    let mut truncated = false;
    loop {
        let count = match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        };
        for byte in &chunk[..count] {
            if *byte == b'\n' || *byte == b'\r' {
                if !truncated {
                    publish_ffmpeg_line(&line, &on_track);
                }
                line.clear();
                truncated = false;
            } else if line.len() < 8192 {
                line.push(*byte);
            } else {
                truncated = true;
            }
        }
    }
    if !truncated {
        publish_ffmpeg_line(&line, &on_track);
    }
}

fn publish_ffmpeg_line(line: &[u8], on_track: &TrackCallback) {
    let text = match std::str::from_utf8(line) {
        Ok(text) => std::borrow::Cow::Borrowed(text),
        Err(_) => encoding_rs::WINDOWS_1252.decode(line).0,
    };
    if let Some((_, title)) = text.split_once("Metadata update for StreamTitle: ") {
        on_track(clean_title(title));
    }
}

pub fn clean_title(title: &str) -> Option<String> {
    let title: String = title
        .chars()
        .filter(|c| !c.is_control())
        .take(512)
        .collect();
    let title = title.trim();
    (!title.is_empty()).then(|| title.to_string())
}

// None means no StreamTitle field; Some(None) explicitly clears the title.
pub fn parse_title(block: &[u8]) -> Option<Option<String>> {
    let bytes = block.split(|byte| *byte == 0).next().unwrap_or_default();
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => std::borrow::Cow::Borrowed(text),
        Err(_) => encoding_rs::WINDOWS_1252.decode(bytes).0,
    };
    let mut rest = text.as_ref();
    while let Some((key, value)) = rest.split_once('=') {
        let value = value.trim_start();
        let quote = value.chars().next()?;
        if quote != '\'' && quote != '"' {
            return None;
        }
        let value = &value[1..];
        let end = value
            .find(&format!("{quote};"))
            .or_else(|| value.strip_suffix(quote).map(str::len))?;
        if key.trim().eq_ignore_ascii_case("StreamTitle") {
            return Some(clean_title(&value[..end]));
        }
        rest = value.get(end + 2..).unwrap_or_default().trim_start();
    }
    None
}

pub struct IcyReader<R> {
    inner: R,
    interval: usize,
    remaining: usize,
    on_track: TrackCallback,
}

impl<R> IcyReader<R> {
    pub fn new(inner: R, interval: usize, on_track: TrackCallback) -> Self {
        Self {
            inner,
            interval,
            remaining: interval,
            on_track,
        }
    }
}

impl<R: Read> Read for IcyReader<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        if self.interval == 0 {
            return self.inner.read(out);
        }
        if self.remaining == 0 {
            let mut size = [0u8];
            if self.inner.read(&mut size)? == 0 {
                return Ok(0);
            }
            let length = usize::from(size[0]) * 16;
            let mut block = [0u8; 255 * 16];
            self.inner.read_exact(&mut block[..length])?;
            if let Some(title) = parse_title(&block[..length]) {
                (self.on_track)(title);
            }
            self.remaining = self.interval;
        }
        let len = out.len().min(self.remaining);
        let count = self.inner.read(&mut out[..len])?;
        self.remaining -= count;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::sync::Mutex;

    fn block(title: &str) -> Vec<u8> {
        let text = format!("StreamTitle='{title}';");
        let count = text.len().div_ceil(16);
        let mut out = vec![count as u8];
        out.extend(text.as_bytes());
        out.resize(1 + count * 16, 0);
        out
    }

    #[test]
    fn strips_metadata_across_small_reads_and_zero_blocks() {
        let titles = Arc::new(Mutex::new(Vec::new()));
        let captured = titles.clone();
        let mut data = b"abcd".to_vec();
        data.extend(block("Artist - 曲目"));
        data.extend(b"efgh\0ijkl");
        data.extend(block(""));
        data.extend(b"mnop");
        let mut reader = IcyReader::new(
            Cursor::new(data),
            4,
            Arc::new(move |title| captured.lock().unwrap().push(title)),
        );
        let mut output: Vec<u8> = Vec::new();
        let mut buf = [0; 3];
        loop {
            let n = reader.read(&mut buf).unwrap();
            if n == 0 {
                break;
            }
            output.extend(&buf[..n]);
        }
        assert_eq!(output, b"abcdefghijklmnop");
        assert_eq!(
            *titles.lock().unwrap(),
            vec![Some("Artist - 曲目".into()), None]
        );
    }

    #[test]
    fn parses_quotes_encodings_and_unrelated_fields() {
        assert_eq!(
            parse_title(b"StreamUrl='https://radio/';StreamTitle='Guns N' Roses - Don't Cry';"),
            Some(Some("Guns N' Roses - Don't Cry".into()))
        );
        assert_eq!(
            parse_title(b"streamtitle='Beyonc\xe9';"),
            Some(Some("Beyoncé".into()))
        );
        assert_eq!(parse_title(b"StreamTitle='';"), Some(None));
        assert_eq!(parse_title(b"StreamUrl='https://radio/';"), None);
        assert_eq!(parse_title(b"StreamTitle='truncated"), None);
    }

    #[test]
    fn truncated_block_is_an_error_and_plain_stream_is_unchanged() {
        let callback: TrackCallback = Arc::new(|_| {});
        let mut reader = IcyReader::new(Cursor::new(b"ab\x02short"), 2, callback.clone());
        assert_eq!(reader.read(&mut [0; 8]).unwrap(), 2);
        assert_eq!(
            reader.read(&mut [0; 8]).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
        let mut plain = IcyReader::new(Cursor::new(b"audio"), 0, callback);
        let mut out = Vec::new();
        plain.read_to_end(&mut out).unwrap();
        assert_eq!(out, b"audio");
    }

    #[test]
    fn ffmpeg_updates_are_bounded_and_keep_utf8_across_reads() {
        let titles = Arc::new(Mutex::new(Vec::new()));
        let captured = titles.clone();
        let mut data = vec![b'x'; 10000];
        data.extend_from_slice(b"Metadata update for StreamTitle: ignored\n");
        data.extend_from_slice(
            "[http @ address] Metadata update for StreamTitle: 艺术家 - 曲目\r\n".as_bytes(),
        );
        data.extend_from_slice(b"Metadata update for StreamTitle: \n");
        read_ffmpeg_metadata(
            Cursor::new(data),
            Arc::new(move |title| captured.lock().unwrap().push(title)),
        );
        assert_eq!(
            *titles.lock().unwrap(),
            vec![Some("艺术家 - 曲目".into()), None]
        );
    }
}
