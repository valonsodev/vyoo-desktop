//! The seek-bar thumbnails Kyoo makes itself: a WebVTT index whose cues point at tiles of one or
//! more sprite sheets, `#xywh=x,y,w,h`. A whole video's previews cost one small text file and
//! one image, so they show at once, with no decoder and no seeking over the network.

use crate::api::{Api, encode_segment};
use anyhow::{Context, Result};
use std::sync::{Arc, Mutex};

/// One tile: the span of the video it stands for and where it sits on its sheet.
#[derive(Clone, Debug, PartialEq)]
struct Cue {
    start: f64,
    end: f64,
    sheet: usize,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

pub struct Sprites {
    cues: Vec<Cue>,
    sheets: Vec<zgui_image::Decoded>,
}

/// Sprites being fetched on another thread, then the result once there is one.
pub type Pending = Arc<Mutex<Option<Arc<Sprites>>>>;

/// Starts fetching a video's sprites in the background. The slot stays empty when the server
/// has none for it, such as for a file it has not processed yet.
pub fn fetch(api: Api, slug: &str) -> Pending {
    let pending = Pending::default();
    let slot = pending.clone();
    let slug = slug.to_owned();
    let _ = std::thread::Builder::new()
        .name("vyoo-sprites".into())
        .spawn(move || match load(&api, &slug) {
            Ok(sprites) => {
                log::info!("{} server thumbnails for {slug}", sprites.cues.len());
                *slot.lock().unwrap() = Some(Arc::new(sprites));
            }
            Err(e) => log::info!("no server thumbnails for {slug}: {e:#}"),
        });
    pending
}

fn load(api: &Api, slug: &str) -> Result<Sprites> {
    let index = api.fetch_bytes(&format!(
        "/api/videos/{}/thumbnails.vtt",
        encode_segment(slug)
    ))?;
    let parsed = parse(&String::from_utf8_lossy(&index));
    anyhow::ensure!(!parsed.is_empty(), "the thumbnail index is empty");
    let mut urls: Vec<String> = Vec::new();
    let mut cues = Vec::with_capacity(parsed.len());
    for (url, mut cue) in parsed {
        cue.sheet = match urls.iter().position(|u| *u == url) {
            Some(i) => i,
            None => {
                urls.push(url);
                urls.len() - 1
            }
        };
        cues.push(cue);
    }
    let sheets = urls
        .iter()
        .map(|url| {
            let bytes = api.fetch_bytes(url)?;
            zgui_image::decode(&bytes, zgui_image::Limits { max_dimension: 16384 })
                .map_err(|e| anyhow::anyhow!("{e}"))
                .with_context(|| format!("could not decode {url}"))
        })
        .collect::<Result<Vec<_>>>()?;
    // A tile that does not fit its sheet would be read out of bounds.
    cues.retain(|cue| {
        let sheet = &sheets[cue.sheet];
        cue.w > 0
            && cue.h > 0
            && cue.x + cue.w <= sheet.size.width
            && cue.y + cue.h <= sheet.size.height
    });
    anyhow::ensure!(!cues.is_empty(), "no thumbnail fits its sheet");
    Ok(Sprites { cues, sheets })
}

/// Cues in order, each with the sheet URL it names. Cues without a tile are left out.
fn parse(vtt: &str) -> Vec<(String, Cue)> {
    let mut cues = Vec::new();
    let mut lines = vtt.lines().map(str::trim);
    while let Some(line) = lines.next() {
        let Some((start, end)) = line.split_once("-->") else {
            continue;
        };
        let (Some(start), Some(end)) = (timestamp(start), timestamp(end)) else {
            continue;
        };
        let Some(target) = lines.next() else { break };
        let Some((url, frag)) = target.split_once("#xywh=") else {
            continue;
        };
        let parts: Vec<u32> = frag.split(',').filter_map(|n| n.trim().parse().ok()).collect();
        let [x, y, w, h] = parts[..] else { continue };
        cues.push((
            url.to_owned(),
            Cue {
                start,
                end,
                sheet: 0,
                x,
                y,
                w,
                h,
            },
        ));
    }
    cues
}

/// `hh:mm:ss.mmm` or `mm:ss.mmm`, in seconds.
fn timestamp(text: &str) -> Option<f64> {
    let text = text.split_whitespace().next()?;
    text.split(':')
        .try_fold(0.0, |total, part| Some(total * 60.0 + part.parse::<f64>().ok()?))
}

impl Sprites {
    /// The tile standing for `seconds`, as an index for [`tile`](Self::tile).
    pub fn find(&self, seconds: f64) -> Option<usize> {
        let after = self.cues.partition_point(|cue| cue.start <= seconds);
        let index = after.checked_sub(1)?;
        // Past the last cue, its tile is still the nearest picture.
        (seconds < self.cues[index].end || after == self.cues.len()).then_some(index)
    }

    /// A tile's size and its texels: gamma-encoded RGBA, four bytes each, top row first.
    pub fn tile(&self, index: usize) -> (u32, u32, Vec<u8>) {
        let cue = &self.cues[index];
        let sheet = &self.sheets[cue.sheet];
        let stride = sheet.size.width as usize * 4;
        let row = cue.w as usize * 4;
        let mut texels = Vec::with_capacity(row * cue.h as usize);
        for y in cue.y..cue.y + cue.h {
            let start = y as usize * stride + cue.x as usize * 4;
            texels.extend_from_slice(&sheet.texels[start..start + row]);
        }
        (cue.w, cue.h, texels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VTT: &str = "WEBVTT\n\n00:00:00.000 --> 00:00:10.000\n/video/abc/thumbnails.jpg#xywh=0,0,256,144\n\n00:00:10.000 --> 00:00:20.000\n/video/abc/thumbnails.jpg#xywh=256,0,256,144\n\n01:00:00.500 --> 01:00:10.000\nb.jpg#xywh=0,144,256,144\n";

    #[test]
    fn reads_cues_and_their_tiles() {
        let cues = parse(VTT);
        assert_eq!(cues.len(), 3);
        assert_eq!(cues[1].0, "/video/abc/thumbnails.jpg");
        assert_eq!((cues[1].1.start, cues[1].1.end, cues[1].1.x), (10.0, 20.0, 256));
        assert_eq!(cues[2].1.start, 3600.5);
        assert_eq!(cues[2].0, "b.jpg");
    }

    #[test]
    fn finds_the_tile_for_a_position_and_cuts_it_out() {
        let sheet = zgui_image::Decoded {
            size: zgui::geom::Size::new(4, 2),
            texels: Arc::new((0..32).collect()),
        };
        let cue = |start, x| Cue {
            start,
            end: start + 10.0,
            sheet: 0,
            x,
            y: 0,
            w: 2,
            h: 2,
        };
        let sprites = Sprites {
            cues: vec![cue(0.0, 0), cue(10.0, 2)],
            sheets: vec![sheet],
        };
        assert_eq!(sprites.find(0.0), Some(0));
        assert_eq!(sprites.find(9.99), Some(0));
        assert_eq!(sprites.find(10.0), Some(1));
        assert_eq!(sprites.find(500.0), Some(1));
        assert_eq!(sprites.find(-1.0), None);
        let (w, h, texels) = sprites.tile(1);
        assert_eq!((w, h), (2, 2));
        assert_eq!(texels, [8, 9, 10, 11, 12, 13, 14, 15, 24, 25, 26, 27, 28, 29, 30, 31]);
    }
}
