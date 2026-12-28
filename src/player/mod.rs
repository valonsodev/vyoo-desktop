//! Playback: opening a Kyoo video, presenting frames into a zgui surface and the controls'
//! state. The frame pacing follows the `videox/examples/zgui-player` host.

mod preferences;
mod episodes;
mod menus;
mod preview;
mod sprites;
pub mod view;

use crate::account::Settings;
use crate::api::{
    Api, ChapterInfo, Entry, FullVideo, HistoryItem, SubtitleInfo, VideoInfo, encode_segment,
};
use crate::config::{Config, PlaybackMode, PlayerConfig, SPEED_MAX, SPEED_MIN};
use crate::subtitle_style::SubtitleLook;
use crate::state::{Ctx, Route};
use anyhow::Context;
use preview::Preview;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak, mpsc};
use std::time::{Duration, Instant};
use videox::{
    AudioTrackId, Event, Feedback, Player, PresentationTiming, Quality, Selection, SubtitleFormat,
    SubtitleTrackId, Track,
};
use videox_wgpu::wgpu30::Output;
use zgui::prelude::*;
use zgui::reactive::{LocalStorage, RenderEffect, StoredValue};
use zgui::surface::{SurfaceEvent, SurfaceHandle};

/// How often progress goes to the server while playing.
const REPORT_EVERY: Duration = Duration::from_secs(10);

// --- presentation timing -----------------------------------------------------------------------

/// Presentation feedback shared between the renderer hook and the player.
#[derive(Default)]
pub struct Display {
    pub surface: Option<Weak<dyn zgui_platform::Surface>>,
    offered: Option<u64>,
    submitted: Option<(u64, Instant)>,
    committed_refresh: Option<Instant>,
    pending_refresh: Option<Instant>,
}

impl Display {
    fn next_refresh(
        &self,
        s: &dyn zgui_platform::Surface,
        snapshot: zgui_platform::PresentationTiming,
        now: Instant,
    ) -> (Duration, Option<Instant>) {
        let refresh = snapshot
            .interval
            .unwrap_or_else(|| zgui_platform::refresh_interval(s.refresh_rate_millihertz()));
        let predicted = snapshot.refresh_after(now).map(|mut next| {
            // A prior commit that already occupies `next` pushes this frame one refresh later.
            if let Some(committed) = self.committed_refresh
                && next <= committed + refresh / 2
            {
                next += refresh;
            }
            next
        });
        (refresh, predicted)
    }

    pub fn before_present(&mut self) {
        let now = Instant::now();
        let target = self.pending_refresh.take().or_else(|| {
            let s = self.surface.as_ref().and_then(Weak::upgrade)?;
            self.next_refresh(s.as_ref(), s.presentation_timing().unwrap_or_default(), now)
                .1
        });
        if let Some(target) = target {
            self.committed_refresh = Some(target);
        }
        if let Some(id) = self.offered.take() {
            self.submitted = Some((id, now));
        }
    }

    fn reset(&mut self) {
        self.offered = None;
        self.submitted = None;
    }

    fn timing(&mut self, player: &mut Player) -> PresentationTiming {
        let Some(s) = self.surface.as_ref().and_then(Weak::upgrade) else {
            return Default::default();
        };
        let now = Instant::now();
        let snapshot = s.presentation_timing().unwrap_or_default();
        if let (Some((id, sent)), Some(presented)) = (self.submitted, snapshot.last_presented)
            && s.reports_presentation()
            && presented >= sent
        {
            player.report_presented(Feedback { id, presented });
            self.submitted = None;
        }
        let (refresh, predicted) = self.next_refresh(s.as_ref(), snapshot, now);
        self.pending_refresh = predicted;
        PresentationTiming { refresh, predicted }
    }
}

// --- opening -------------------------------------------------------------------------------

/// A subtitle file the server keeps beside the video, downloaded for libass.
#[derive(Clone, Debug, PartialEq)]
pub struct ExtSub {
    pub label: String,
    /// The file's format, as `SRT`.
    pub format: String,
    /// Whether the viewer's subtitle style applies to it.
    pub takes_style: bool,
    pub path: String,
    pub language: Option<String>,
    pub is_default: bool,
    pub is_forced: bool,
}

/// Wakes the UI thread from decoder and timer threads.
#[derive(Clone)]
pub struct Waker {
    pub tick: RwSignal<u64>,
    pub wake: Arc<dyn Fn() + Send + Sync>,
}

impl Waker {
    /// The returned guard keeps the waker live; drop it when the view goes away.
    pub fn new() -> (Self, Arc<()>) {
        let tick = RwSignal::new(0u64);
        let ui = ui();
        let lifetime = Arc::new(());
        let active = Arc::downgrade(&lifetime);
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let active = active.clone();
            ui.post(move || {
                if active.upgrade().is_some() {
                    let _ = tick.try_update(|n| *n += 1);
                }
            });
        });
        (Self { tick, wake }, lifetime)
    }
}

pub struct Opened {
    pub player: Player,
    pub video: FullVideo,
    pub info: VideoInfo,
    pub subs: Vec<ExtSub>,
    settings: Option<Settings>,
    external_sub: Option<usize>,
    /// The server's seek-bar thumbnails, fetched while the stream opens.
    sprites: sprites::Pending,
}

/// Fetches the video's metadata and opens its stream where it was left, or at its start with
/// `from_start`. Blocks on the network.
pub fn open(
    api: &Api,
    slug: &str,
    device: Option<Arc<videox::Device>>,
    wake: Arc<dyn Fn() + Send + Sync>,
    settings: Option<Settings>,
    playback_mode: PlaybackMode,
    from_start: bool,
) -> anyhow::Result<Opened> {
    let sprites = sprites::fetch(api.clone(), slug);
    // Asked together, so opening waits for the slowest answer rather than for their sum.
    let (video, info, settings) = std::thread::scope(|scope| {
        let info = scope.spawn(|| api.video_info(slug));
        let account = (settings.is_none() && api.token().is_some())
            .then(|| scope.spawn(|| crate::account::me(api)));
        let video = api.video(slug);
        let settings = settings.or_else(|| {
            let account = account?.join().unwrap().ok()?;
            Some(account.settings())
        });
        (video, info.join().unwrap(), settings)
    });
    let video = video?;
    let info = info.unwrap_or_else(|e| {
        log::warn!("no media info for {slug}: {e:#}");
        VideoInfo::default()
    });
    let client = crate::api::client_id();
    let headers = api.ffmpeg_headers()?;
    let initial_style = Config::load().subtitles.style();
    let open = |url: &str| {
        let wake = wake.clone();
        Player::builder(url)
            .device(device.clone())
            .wake(move || wake())
            .headers(headers.clone())
            .subtitle_style(initial_style.clone())
            .open()
    };
    let force_hls = playback_mode == PlaybackMode::Hls || std::env::var_os("VYOO_HLS").is_some();
    let mut player = if force_hls {
        open(api.hls_url(slug, &client)?.as_str())?
    } else {
        match open(api.direct_url(slug, &client)?.as_str()) {
            Ok(p) => p,
            Err(direct) => {
                log::warn!("direct play failed, trying HLS: {direct:#}");
                open(api.hls_url(slug, &client)?.as_str())?
            }
        }
    };
    if std::env::var_os("VIDEO_MUTE").is_some() {
        player.set_volume(0.0);
    }
    let subs = download_subtitles(api, &video, &info.subtitles);
    let external_sub = settings.as_ref().and_then(|settings| {
        preferences::select_tracks(&mut player, &video, &info, &subs, settings)
    });
    if !from_start
        && let Some(p) = &video.progress
        && let Some(time) = p.time
        && p.percent.unwrap_or(0.0) < 95.0
        && time > 5.0
        && player.info().seekable
    {
        let _ = player.seek(Duration::from_secs_f64(time));
    }
    Ok(Opened {
        player,
        video,
        info,
        subs,
        settings,
        external_sub,
        sprites,
    })
}

/// How many subtitle files are downloaded at once.
const SUBTITLE_REQUESTS: usize = 6;

fn download_subtitles(api: &Api, video: &FullVideo, subs: &[SubtitleInfo]) -> Vec<ExtSub> {
    let Some(dir) = dirs::cache_dir().map(|d| d.join("vyoo").join("subtitles")) else {
        return Vec::new();
    };
    let _ = std::fs::create_dir_all(&dir);
    let external: Vec<_> = subs.iter().enumerate().filter(|(_, s)| s.is_external).collect();
    let mut out = Vec::with_capacity(external.len());
    for batch in external.chunks(SUBTITLE_REQUESTS) {
        std::thread::scope(|scope| {
            let running: Vec<_> = batch
                .iter()
                .map(|(i, s)| scope.spawn(|| download_subtitle(api, &dir, &video.id, s, *i)))
                .collect();
            out.extend(running.into_iter().filter_map(|t| t.join().unwrap()));
        });
    }
    out
}

fn download_subtitle(
    api: &Api,
    dir: &Path,
    video: &str,
    s: &SubtitleInfo,
    i: usize,
) -> Option<ExtSub> {
    let link = s.link.as_ref()?;
    let path = subtitle_path(dir, video, link, s.extension.as_deref());
    if !path.exists()
        && let Err(e) = save_subtitle(api, link, &path)
    {
        log::warn!("subtitle {link}: {e:#}");
        return None;
    }
    let codec = s.codec.as_deref().unwrap_or("");
    Some(ExtSub {
        label: subtitle_label(s, i),
        format: crate::lang::format_name(codec),
        takes_style: crate::lang::takes_style(codec),
        path: path.to_str()?.to_owned(),
        language: s.language.clone(),
        is_default: s.is_default,
        is_forced: s.is_forced,
    })
}

/// Where a subtitle file is kept. It is named after its link, because its place in the server's
/// list changes when files are added beside the video. The id and extension come from the server
/// and are encoded, so they cannot name a file outside `dir`.
fn subtitle_path(dir: &Path, video: &str, link: &str, extension: Option<&str>) -> PathBuf {
    let mut hash = DefaultHasher::new();
    link.hash(&mut hash);
    dir.join(format!(
        "{}-{:016x}.{}",
        encode_segment(video),
        hash.finish(),
        encode_segment(extension.unwrap_or("ass")),
    ))
}

/// Downloads a subtitle file whole before giving it its name, so a download cut short is not
/// taken for the file later.
fn save_subtitle(api: &Api, link: &str, path: &Path) -> anyhow::Result<()> {
    let bytes = api.fetch_bytes(link)?;
    anyhow::ensure!(bytes.len() < 32 << 20, "the file is too large");
    let dir = path.parent().context("no folder to save in")?;
    let mut pending = tempfile::NamedTempFile::new_in(dir)?;
    pending.write_all(&bytes)?;
    pending.persist(path)?;
    Ok(())
}

fn subtitle_label(s: &SubtitleInfo, i: usize) -> String {
    crate::lang::track_name(
        s.title.as_deref().unwrap_or(""),
        s.language.as_deref().unwrap_or(""),
        s.is_forced,
        i,
    )
}

/// The panels the player's controls open, one at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Speed,
    Audio,
    Subtitles,
    /// The subtitle style, opened from [`Menu::Subtitles`].
    SubtitleStyle,
    Chapters,
    Quality,
    Episodes,
}

// --- media metadata -----------------------------------------------------------------------------

/// A track as the player's menus list it.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackRow<I> {
    pub id: I,
    /// Its language and what its title adds, as `English (Forced)`.
    pub name: String,
    /// Its format, as `SRT` or `EAC3`.
    pub format: String,
    /// For subtitles, whether the viewer's style applies to it.
    pub takes_style: bool,
}

impl<I> TrackRow<I> {
    fn new<F>(track: &Track<I, F>, index: usize, takes_style: bool) -> Self
    where
        I: Copy,
    {
        let tag = |tag: &'_ Option<String>| tag.clone().unwrap_or_default();
        Self {
            id: track.id,
            name: crate::lang::track_name(&tag(&track.title), &tag(&track.language), track.is_forced, index),
            format: crate::lang::format_name(&track.codec),
            takes_style,
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct MediaMeta {
    pub duration: Option<f64>,
    pub seekable: bool,
    pub aspect: f32,
    pub audio_tracks: Vec<TrackRow<AudioTrackId>>,
    pub subtitle_tracks: Vec<TrackRow<SubtitleTrackId>>,
    /// Index, start in microseconds, title and formatted start.
    pub chapters: Vec<(usize, i64, String, String)>,
    pub variants: Vec<(videox::VideoTrackId, String)>,
}

impl MediaMeta {
    fn from_player(player: &Player, fallback_duration: Option<f64>) -> Self {
        let info = player.info();
        let selection = player.selection();
        let video = info.video_track(selection.video);
        let chapters = info
            .chapters
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let title = c.title.clone().unwrap_or_else(|| format!("Chapter {}", i + 1));
                (i, c.start.as_micros(), title, format_time(c.start.as_secs_f64()))
            })
            .collect();
        Self {
            duration: info
                .duration
                .map(|d| d.as_secs_f64())
                .or(fallback_duration),
            seekable: info.seekable,
            aspect: video.and_then(|v| v.format.display_aspect()).unwrap_or(16.0 / 9.0),
            audio_tracks: info
                .audio
                .iter()
                .enumerate()
                .map(|(i, t)| TrackRow::new(t, i, false))
                .collect(),
            subtitle_tracks: info
                .subtitles
                .iter()
                .enumerate()
                .map(|(i, t)| TrackRow::new(t, i, t.format == SubtitleFormat::Text))
                .collect(),
            chapters,
            variants: player
                .variants()
                .into_iter()
                .map(|v| (v.track, format_bitrate(v.bitrate)))
                .collect(),
        }
    }
}

// --- controller --------------------------------------------------------------------------------

#[derive(Default)]
struct ScrubTracker {
    in_flight: Option<Instant>,
    last_target: Option<f64>,
    pending: Option<f64>,
}

/// What progress reporting needs after the player is gone.
#[derive(Default)]
struct Report {
    position: f64,
    duration: Option<f64>,
    sent_at: Option<Instant>,
    sent_position: f64,
}

#[derive(Clone, Copy)]
pub struct Controller {
    pub(super) ctx: Ctx,
    pub player: StoredValue<Player, LocalStorage>,
    pub video: StoredValue<FullVideo, LocalStorage>,
    pub kyoo_chapters: StoredValue<Vec<ChapterInfo>, LocalStorage>,
    settings: StoredValue<Option<Settings>, LocalStorage>,
    pub ext_subs: RwSignal<Vec<ExtSub>>,
    report: StoredValue<Arc<Mutex<Report>>, LocalStorage>,
    pub meta: RwSignal<MediaMeta>,
    pub playing: RwSignal<bool>,
    pub ended: RwSignal<bool>,
    pub buffering: RwSignal<bool>,
    pub position: RwSignal<f64>,
    pub scrubbing: RwSignal<Option<f64>>,
    pub scrub_resume: RwSignal<bool>,
    scrub_tracker: StoredValue<ScrubTracker, LocalStorage>,
    pub volume: RwSignal<f32>,
    last_volume: RwSignal<f32>,
    pub speed: RwSignal<f64>,
    pub sub_delay_ms: RwSignal<i64>,
    /// Index into `ext_subs` when a server subtitle file is shown.
    pub external_sub: RwSignal<Option<usize>>,
    pub selection: RwSignal<Selection>,
    pub quality: RwSignal<Quality>,
    /// The panel open over the controls, if any.
    pub menu: RwSignal<Option<Menu>>,
    /// How text subtitles look, as saved on this device.
    pub look: RwSignal<SubtitleLook>,
    look_settle: crate::ui::subtitle_editor::Debounce,
    /// Whether the style's font list is open. It floats above the page, outside the panel.
    pub font_list_open: RwSignal<bool>,
    /// Where text subtitles sit on the newest picture, as `[x, y, width, height]` fractions of
    /// the video, while the style is open.
    pub sub_bounds: RwSignal<Option<videox::SubtitleBounds>>,
    pub notice: RwSignal<Option<(Instant, String)>>,
    pub tick: RwSignal<u64>,
    /// Seek-bar thumbnails.
    pub preview: Preview,
    /// Whether the server was asked to get the next episode ready.
    next_prepared: StoredValue<bool, LocalStorage>,
}

impl Controller {
    pub fn wake(self) {
        self.tick.update(|n| *n += 1);
    }

    pub fn show_notice(self, message: impl Into<String>) {
        self.notice.set(Some((
            Instant::now() + Duration::from_millis(2200),
            message.into(),
        )));
    }

    fn clear_expired_notice(self) {
        if let Some(until) = self.notice.with_untracked(|notice| notice.as_ref().map(|n| n.0))
            && Instant::now() >= until
        {
            self.notice.set(None);
        }
    }

    pub fn toggle_play(self) {
        if self.scrubbing.get_untracked().is_some() {
            self.scrub_resume.update(|r| *r = !*r);
            return;
        }
        let Some((is_playing, is_ended, pos)) = self.player.try_update_value(|p| {
            if p.is_ended() && p.info().seekable {
                let _ = p.seek(Duration::ZERO);
                p.play();
            } else if p.is_playing() {
                p.pause();
            } else {
                p.play();
            }
            (p.is_playing(), p.is_ended(), p.position().as_secs_f64())
        }) else {
            return;
        };
        self.playing.set(is_playing);
        self.ended.set(is_ended);
        self.position.set(pos);
        if !is_playing {
            self.report_progress(true);
        }
        self.wake();
    }

    fn clamp_pos(self, secs: f64) -> Option<f64> {
        self.meta.with_untracked(|meta| {
            meta.seekable.then(|| match meta.duration {
                Some(dur) => secs.clamp(0.0, dur),
                None => secs.max(0.0),
            })
        })
    }

    pub fn seek_to(self, secs: f64) {
        let Some(clamped) = self.clamp_pos(secs) else {
            return;
        };
        let ok = self
            .player
            .try_update_value(|p| p.seek(Duration::from_secs_f64(clamped)).is_ok())
            .unwrap_or(false);
        if ok {
            self.ended.set(false);
            self.position.set(clamped);
            self.wake();
        }
    }

    pub fn seek_by(self, delta: f64) {
        let base = self
            .scrubbing
            .get_untracked()
            .unwrap_or_else(|| self.position.get_untracked());
        self.seek_to(base + delta);
    }

    pub fn seek_fraction(self, fraction: f64) {
        if let Some(dur) = self.meta.with_untracked(|meta| meta.duration) {
            self.seek_to(dur * fraction.clamp(0.0, 1.0));
        }
    }

    pub fn begin_scrub(self, secs: f64) {
        let Some(target) = self.clamp_pos(secs) else {
            return;
        };
        let was_playing = self
            .player
            .try_update_value(|p| {
                let playing = p.is_playing();
                if playing {
                    p.pause();
                }
                let _ = p.seek(Duration::from_secs_f64(target));
                playing
            })
            .unwrap_or(false);
        self.scrub_resume.set(was_playing);
        self.playing.set(false);
        self.ended.set(false);
        self.scrubbing.set(Some(target));
        self.position.set(target);
        self.scrub_tracker.set_value(ScrubTracker {
            in_flight: Some(Instant::now()),
            last_target: Some(target),
            pending: None,
        });
        self.wake();
    }

    fn dispatch_scrub_seek(self, target: f64) {
        let ok = self
            .player
            .try_update_value(|p| p.seek(Duration::from_secs_f64(target)).is_ok())
            .unwrap_or(false);
        if ok {
            self.ended.set(false);
            self.position.set(target);
            self.scrub_tracker.update_value(|t| {
                t.in_flight = Some(Instant::now());
                t.last_target = Some(target);
                t.pending = None;
            });
            self.wake();
        }
    }

    pub fn update_scrub(self, secs: f64) {
        if self.scrubbing.get_untracked().is_none() {
            return;
        }
        let Some(target) = self.clamp_pos(secs) else {
            return;
        };
        self.scrubbing.set(Some(target));
        let now = Instant::now();
        let dispatch_now = self
            .scrub_tracker
            .try_update_value(|t| {
                let busy = t.in_flight.is_some_and(|at| {
                    now.saturating_duration_since(at) < Duration::from_millis(250)
                });
                if busy {
                    t.pending = Some(target);
                    false
                } else {
                    t.last_target
                        .is_none_or(|prev| (target - prev).abs() >= 0.015)
                }
            })
            .unwrap_or(false);
        if dispatch_now {
            self.dispatch_scrub_seek(target);
        }
    }

    fn on_scrub_frame_settled(self) {
        if self.scrubbing.get_untracked().is_none() {
            return;
        }
        let next = self
            .scrub_tracker
            .try_update_value(|t| {
                t.in_flight = None;
                let pending = t.pending.take()?;
                t.last_target
                    .is_none_or(|prev| (pending - prev).abs() >= 0.015)
                    .then_some(pending)
            })
            .flatten();
        if let Some(target) = next {
            self.dispatch_scrub_seek(target);
        }
    }

    pub fn finish_scrub(self, secs: f64) {
        let Some(prev_target) = self.scrubbing.get_untracked() else {
            return;
        };
        let target = self.clamp_pos(secs).unwrap_or(prev_target);
        let resume = self.scrub_resume.get_untracked();
        let needs_seek = self.scrub_tracker.with_value(|t| {
            t.last_target
                .is_none_or(|pos| (target - pos).abs() >= 0.005)
        });
        let at_end = self
            .meta
            .with_untracked(|meta| meta.duration)
            .is_some_and(|dur| target >= dur - 0.01);

        self.scrubbing.set(None);
        self.scrub_resume.set(false);
        self.scrub_tracker.set_value(ScrubTracker::default());

        let Some((is_playing, is_ended)) = self.player.try_update_value(|p| {
            if needs_seek || (resume && !at_end && p.is_ended()) {
                let _ = p.seek(Duration::from_secs_f64(target));
            }
            if resume && !at_end {
                p.play();
            }
            (p.is_playing(), p.is_ended())
        }) else {
            return;
        };
        self.playing.set(is_playing);
        self.ended.set(is_ended);
        self.position.set(target);
        self.wake();
    }

    pub fn cancel_scrub(self) {
        if self.scrubbing.get_untracked().is_none() {
            return;
        }
        let resume = self.scrub_resume.get_untracked();
        self.scrubbing.set(None);
        self.scrub_resume.set(false);
        self.scrub_tracker.set_value(ScrubTracker::default());
        if resume
            && let Some((is_playing, is_ended)) = self.player.try_update_value(|p| {
                p.play();
                (p.is_playing(), p.is_ended())
            })
        {
            self.playing.set(is_playing);
            self.ended.set(is_ended);
            self.wake();
        }
    }

    pub fn set_volume(self, v: f32) {
        let v = v.clamp(0.0, 1.0);
        self.player.update_value(|p| p.set_volume(v));
        self.volume.set(v);
        if v > 0.01 {
            self.last_volume.set(v);
        }
    }

    pub fn adjust_volume(self, delta: f32) {
        self.set_volume(self.volume.get_untracked() + delta);
    }

    pub fn toggle_mute(self) {
        if self.volume.get_untracked() > 0.005 {
            self.set_volume(0.0);
        } else {
            let restore = self.last_volume.get_untracked();
            self.set_volume(if restore > 0.01 { restore } else { 1.0 });
        }
    }

    pub fn set_speed(self, speed: f64) {
        let speed = speed.clamp(SPEED_MIN, SPEED_MAX);
        if let Some(applied) = self.player.try_update_value(|p| {
            p.set_speed(speed);
            p.speed()
        }) {
            self.speed.set(applied);
            self.show_notice(format!("Speed {}", format_speed(applied)));
            self.wake();
        }
    }

    pub fn step_speed(self, dir: isize) {
        let step = self.ctx.player_config.with_untracked(PlayerConfig::speed_step);
        let current = self.speed.get_untracked();
        let next = ((current + dir as f64 * step) * 100.0).round() / 100.0;
        self.set_speed(next.clamp(SPEED_MIN, SPEED_MAX));
    }

    /// Changes how text subtitles look, here and in later videos. Each change shows on the next
    /// pictures, and videox draws a paused one again. Saving waits until changes stop.
    pub fn set_look(self, look: SubtitleLook) {
        if self.look.with_untracked(|current| *current == look) {
            return;
        }
        let style = look.style();
        self.look.set(look);
        self.player.try_update_value(|p| p.set_subtitle_style(Some(style)));
        self.look_settle.run(250, move || {
            let Some(look) = self.look.try_get_untracked() else {
                return;
            };
            Config::update_or_warn(|config| config.subtitles = look);
        });
        self.wake();
    }

    pub fn adjust_sub_delay(self, delta_ms: i64) {
        self.set_sub_delay(self.sub_delay_ms.get_untracked() + delta_ms);
    }

    pub fn set_sub_delay(self, delay_ms: i64) {
        let delay_ms = delay_ms.clamp(-60_000, 60_000);
        self.player.try_update_value(|p| {
            p.set_subtitle_delay(videox::SubtitleDelay::from_millis(delay_ms))
        });
        self.sub_delay_ms.set(delay_ms);
        self.show_notice(format!("Subtitle delay {}", format_delay_ms(delay_ms)));
        self.wake();
    }

    pub fn select_audio(self, id: Option<AudioTrackId>) {
        let mut sel = self.selection.get_untracked();
        if sel.audio == id {
            return;
        }
        sel.audio = id;
        if let Some(updated) = self.player.try_update_value(|p| {
            let _ = p.select(sel);
            p.selection()
        }) {
            self.selection.set(updated);
            self.wake();
        }
    }

    pub fn select_subtitle(self, id: Option<SubtitleTrackId>) {
        let mut sel = self.selection.get_untracked();
        let had_external = self.external_sub.get_untracked().is_some();
        if sel.subtitle == id && !had_external {
            return;
        }
        sel.subtitle = id;
        if let Some(updated) = self.player.try_update_value(|p| {
            if id.is_none() && had_external {
                p.clear_external_subtitles();
            } else {
                let _ = p.select(sel);
            }
            p.selection()
        }) {
            self.external_sub.set(None);
            self.selection.set(updated);
            self.wake();
        }
    }

    pub fn select_external(self, index: usize) {
        let Some(sub) = self.ext_subs.get_untracked().get(index).cloned() else {
            return;
        };
        if self.external_sub.get_untracked() == Some(index) {
            return;
        }
        let Some(result) = self
            .player
            .try_update_value(|p| p.set_external_subtitles(&sub.path))
        else {
            return;
        };
        if let Err(error) = result {
            self.show_notice(format!("Could not load subtitles: {error}"));
            return;
        }
        self.external_sub.set(Some(index));
        let sel = self.player.with_value(|p| p.selection());
        self.selection.set(sel);
        self.wake();
    }

    pub fn toggle_subtitles(self) {
        if self.external_sub.get_untracked().is_some()
            || self.selection.get_untracked().subtitle.is_some()
        {
            self.select_subtitle(None);
            self.show_notice("Subtitles off");
        } else if let Some(TrackRow { id, name, .. }) =
            self.meta.with_untracked(|meta| meta.subtitle_tracks.first().cloned())
        {
            self.select_subtitle(Some(id));
            self.show_notice(format!("Subtitles: {name}"));
        } else if let Some(label) = self.ext_subs.with_untracked(|subs| subs.first().map(|sub| sub.label.clone())) {
            self.select_external(0);
            self.show_notice(format!("Subtitles: {label}"));
        }
    }

    pub fn jump_chapter(self, index: usize) {
        let Some((_, start_us, title, _)) = self.meta.with_untracked(|meta| meta.chapters.get(index).cloned()) else {
            return;
        };
        let ok = self
            .player
            .try_update_value(|p| p.seek_to_chapter(index).is_ok())
            .unwrap_or(false);
        if ok {
            self.ended.set(false);
            self.position.set(start_us.max(0) as f64 / 1e6);
            self.menu.set(None);
            self.show_notice(title);
            self.wake();
        }
    }

    pub fn set_quality(self, q: Quality) {
        if self.quality.get_untracked() == q {
            return;
        }
        if let Some((updated_q, updated_sel)) = self.player.try_update_value(|p| {
            let _ = p.set_quality(q);
            (p.quality(), p.selection())
        }) {
            self.quality.set(updated_q);
            self.selection.set(updated_sel);
            self.wake();
        }
    }

    /// The server chapter that covers `pos` and is worth skipping: intro, recap or credits.
    pub fn skippable(self, pos: f64) -> Option<ChapterInfo> {
        self.kyoo_chapters.with_value(|cs| {
            cs.iter()
                .find(|c| {
                    matches!(c.kind.as_str(), "intro" | "recap" | "credits" | "preview")
                        && self.chapter_mode(c) != preferences::ChapterMode::Disabled
                        && pos >= c.start_time
                        && pos < c.end_time - 1.0
                })
                .cloned()
        })
    }

    fn chapter_mode(self, chapter: &ChapterInfo) -> preferences::ChapterMode {
        self.settings
            .with_value(|settings| preferences::chapter_mode(settings.as_ref(), chapter))
    }

    fn final_credits(self, chapter: &ChapterInfo) -> bool {
        chapter.kind == "credits"
            && self.meta.with_untracked(|meta| {
                meta.duration
                    .is_some_and(|duration| chapter.end_time + 3.0 >= duration)
            })
    }

    pub fn next_video(self) -> Option<(String, String)> {
        self.video.with_value(|v| {
            let next = v.next.as_ref()?;
            let slug = next.video.clone()?;
            let label = next
                .entry
                .as_ref()
                .map(|e| match e.number_label() {
                    Some(n) => format!("{n} · {}", e.title()),
                    None => e.title(),
                })
                .unwrap_or_else(|| slug.clone());
            Some((slug, label))
        })
    }

    /// The entry of the next episode, for its picture and length.
    pub fn next_entry(self) -> Option<Entry> {
        self.video.with_value(|v| v.next.as_ref()?.entry.clone())
    }

    pub fn play_next(self) {
        if let Some((slug, _)) = self.next_video() {
            self.play_video(slug);
        }
    }

    /// Leaves this video for another one, saving how far it was watched.
    pub fn play_video(self, slug: String) {
        self.report_progress(true);
        self.ctx.replace(Route::Watch { slug });
    }

    pub fn previous_video(self) -> Option<String> {
        self.video
            .with_value(|v| v.previous.as_ref().and_then(|p| p.video.clone()))
    }

    pub fn play_previous(self) {
        if let Some(slug) = self.previous_video() {
            self.play_video(slug);
        }
    }

    /// Sends the watch position to the server, at most every [`REPORT_EVERY`] unless `force`.
    pub fn report_progress(self, force: bool) {
        let report = self.report.get_value();
        let item = self.video.with_value(|v| history_item(v, &report, force));
        if let Some(item) = item {
            let api = self.ctx.api();
            std::thread::spawn(move || {
                if let Err(e) = api.save_progress(item) {
                    log::warn!("could not save progress: {e:#}");
                }
            });
        }
    }

    fn sync_from_player(self, p: &Player, frame_prepared: bool) {
        self.clear_expired_notice();
        let is_playing = p.is_playing();
        if self.playing.get_untracked() != is_playing {
            self.playing.set(is_playing);
        }
        let is_ended = p.is_ended();
        if self.ended.get_untracked() != is_ended {
            self.ended.set(is_ended);
        }
        let duration = self.meta.with_untracked(|meta| meta.duration);
        let raw_pos = if is_ended {
            duration.unwrap_or_else(|| p.position().as_secs_f64())
        } else {
            p.position().as_secs_f64()
        };
        // Skip CSS updates on refreshes without a new frame: each UI commit takes a refresh slot.
        let pos_delta = (self.position.get_untracked() - raw_pos).abs();
        if frame_prepared || is_ended || !is_playing && pos_delta >= 0.005 || pos_delta >= 0.05 {
            self.position.set(raw_pos);
        }
        let sel = p.selection();
        if self.selection.get_untracked() != sel {
            self.selection.set(sel);
        }
        let q = p.quality();
        if self.quality.get_untracked() != q {
            self.quality.set(q);
        }
        {
            let report = self.report.get_value();
            let mut r = report.lock().unwrap();
            r.position = raw_pos;
            r.duration = duration;
        }
        if is_playing {
            self.report_progress(false);
            if duration.is_some_and(|d| d - raw_pos <= PREPARE_NEXT_WITHIN) {
                self.prepare_next();
            }
        }
    }

    /// Asks the server once to get the next episode ready, so it starts sooner.
    fn prepare_next(self) {
        if self.next_prepared.get_value() {
            return;
        }
        self.next_prepared.set_value(true);
        let Some((slug, _)) = self.next_video() else {
            return;
        };
        let api = self.ctx.api();
        std::thread::spawn(move || {
            let path = format!("/api/videos/{}/prepare", encode_segment(&slug));
            match api.send("GET", &path, None) {
                Ok(()) => log::debug!("asked the server to prepare {slug}"),
                Err(e) => log::warn!("could not prepare {slug}: {e:#}"),
            }
        });
    }
}

/// How close to the end, in seconds, the next episode is prepared.
const PREPARE_NEXT_WITHIN: f64 = 180.0;

/// The history entry to send, or `None` when nothing changed or it is too soon.
fn history_item(video: &FullVideo, report: &Mutex<Report>, force: bool) -> Option<HistoryItem> {
    let mut r = report.lock().unwrap();
    let now = Instant::now();
    if !force
        && r.sent_at
            .is_some_and(|t| now.duration_since(t) < REPORT_EVERY)
    {
        return None;
    }
    if r.sent_at.is_none() && !force {
        // Start the clock at the first frame rather than reporting position zero at once.
        r.sent_at = Some(now);
        return None;
    }
    if (r.position - r.sent_position).abs() < 1.0 {
        return None;
    }
    let duration = r.duration?;
    if duration <= 0.0 {
        return None;
    }
    let entry = video.entries.first()?;
    r.sent_at = Some(now);
    r.sent_position = r.position;
    Some(HistoryItem {
        entry: entry.id.clone(),
        video_id: Some(video.id.clone()),
        percent: ((r.position / duration) * 100.0).round().clamp(0.0, 100.0) as i64,
        time: r.position.round() as i64,
        played_date: None,
        external: false,
    })
}

/// Schedules redraws for hosts without frame callbacks. A new deadline replaces the last.
fn deadline_timer(notify: Arc<dyn Fn() + Send + Sync>) -> mpsc::Sender<Option<Instant>> {
    let (schedule, timer) = mpsc::channel::<Option<Instant>>();
    std::thread::spawn(move || {
        let mut next = None::<Instant>;
        loop {
            let msg = match next {
                None => timer
                    .recv()
                    .map_err(|_| mpsc::RecvTimeoutError::Disconnected),
                Some(at) => timer.recv_timeout(at.saturating_duration_since(Instant::now())),
            };
            match msg {
                Ok(at) => next = at,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    next = None;
                    notify();
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    schedule
}

/// Wires an opened player to a surface. All GPU work and player polling stay on the UI thread.
pub fn start(ctx: Ctx, opened: Opened, waker: Waker) -> (SurfaceHandle, Controller) {
    let Opened {
        player,
        video,
        info,
        subs,
        settings,
        external_sub,
        sprites,
    } = opened;
    let mut output: Output = ctx.output.get_value();
    let display = ctx.display.get_value();
    display.lock().unwrap().reset();
    let handle = SurfaceHandle::new(Default::default());
    let tick = waker.tick;
    let (tx, rx) = mpsc::channel();
    let events_wake = waker.wake.clone();
    handle.set_events(move |event| {
        let _ = tx.send(event);
        events_wake();
    });

    let look = Config::load().subtitles;
    let meta = RwSignal::new(MediaMeta::from_player(&player, info.duration));
    let initial_vol = player.volume();
    let initial_sel = player.selection();
    let initial_quality = player.quality();
    let initial_pos = player.position().as_secs_f64();
    let player_store = StoredValue::new_local(player);
    let output_size = StoredValue::new_local(None::<(u32, u32)>);
    let report = Arc::new(Mutex::new(Report {
        position: initial_pos,
        sent_position: initial_pos,
        duration: meta.with_untracked(|meta| meta.duration),
        sent_at: None,
    }));
    let ctrl = Controller {
        ctx,
        player: player_store,
        video: StoredValue::new_local(video),
        kyoo_chapters: StoredValue::new_local(info.chapters),
        settings: StoredValue::new_local(settings),
        ext_subs: RwSignal::new(subs),
        report: StoredValue::new_local(report.clone()),
        meta,
        playing: RwSignal::new(false),
        ended: RwSignal::new(false),
        buffering: RwSignal::new(true),
        position: RwSignal::new(initial_pos),
        scrubbing: RwSignal::new(None),
        scrub_resume: RwSignal::new(false),
        scrub_tracker: StoredValue::new_local(ScrubTracker::default()),
        next_prepared: StoredValue::new_local(false),
        volume: RwSignal::new(initial_vol),
        last_volume: RwSignal::new(if initial_vol > 0.01 { initial_vol } else { 1.0 }),
        speed: RwSignal::new(1.0),
        sub_delay_ms: RwSignal::new(0),
        external_sub: RwSignal::new(external_sub),
        selection: RwSignal::new(initial_sel),
        quality: RwSignal::new(initial_quality),
        menu: RwSignal::new(None),
        look: RwSignal::new(look),
        look_settle: crate::ui::subtitle_editor::Debounce::new(),
        font_list_open: RwSignal::new(false),
        sub_bounds: RwSignal::new(None),
        notice: RwSignal::new(None),
        tick,
        preview: Preview::new(waker.wake.clone()),
    };
    ctrl.preview.set_sprites(sprites);

    let timers = Timers::current();
    let schedule = timers.is_none().then(|| deadline_timer(waker.wake.clone()));
    let mut attached = false;
    // Whether to play once the surface is on screen: at first, and after hiding it stopped
    // playback. A video the viewer paused stays paused when the window comes back.
    let mut play_when_shown = true;
    let mut first_frame = false;
    let sink = handle.clone();
    let effect = RenderEffect::new(move |previous: Option<Option<_>>| {
        drop(previous);
        tick.get();
        let mut scrub_settled = false;
        let mut keep_polling = false;
        let deadline = player_store.try_update_value(|p| {
            for event in rx.try_iter() {
                match event {
                    SurfaceEvent::Attached { size, .. } | SurfaceEvent::Resized { size, .. } => {
                        output_size.set_value(Some((size.width, size.height)));
                        let _ = p.set_output_size(Some((size.width, size.height)));
                        attached = true;
                        if std::mem::take(&mut play_when_shown) {
                            p.play();
                        }
                    }
                    SurfaceEvent::DeviceLost { gpu } => {
                        output = Output::attach(gpu.device(), gpu.queue());
                        p.set_output(None, false);
                        ctrl.preview.reset();
                    }
                    SurfaceEvent::Detached => {
                        ctrl.preview.hide();
                        attached = false;
                        play_when_shown |= p.is_playing();
                        p.pause();
                    }
                    SurfaceEvent::Visible(visible) => {
                        if !visible {
                            ctrl.preview.hide();
                            play_when_shown |= p.is_playing();
                            p.pause();
                        } else if attached
                            && ctrl.scrubbing.get_untracked().is_none()
                            && std::mem::take(&mut play_when_shown)
                        {
                            p.play();
                        }
                    }
                }
            }
            if !attached {
                return None;
            }
            let timing = display.lock().unwrap().timing(p);
            let mut frame_prepared = false;
            if let Some((id, frame)) = p.prepare_frame(timing) {
                frame_prepared = true;
                scrub_settled = true;
                let bounds = frame.subtitle_bounds;
                if ctrl.sub_bounds.get_untracked() != bounds {
                    ctrl.sub_bounds.set(bounds);
                }
                if !first_frame {
                    first_frame = true;
                    ctrl.buffering.set(false);
                }
                match output.texture(frame) {
                    Ok(t) => {
                        display.lock().unwrap().offered = Some(id);
                        sink.present(Arc::new(t));
                    }
                    Err(e) => log::error!("{e:#}"),
                }
            }
            while let Some(e) = p.event() {
                match &e {
                    Event::QualityChanged(_) => ctrl.selection.set(p.selection()),
                    Event::Ended => scrub_settled = true,
                    Event::Error(msg) => {
                        scrub_settled = true;
                        ctrl.show_notice(format!("Playback error: {msg}"));
                    }
                    _ => {}
                }
                log::info!("{e:?}");
            }
            ctrl.preview.poll(p, &output);
            ctrl.sync_from_player(p, frame_prepared);
            keep_polling = p.is_playing();
            schedule.as_ref().and_then(|_| p.next_deadline(timing))
        });
        let next_frame = if keep_polling {
            if let Some(timers) = &timers {
                // Poll on every rendered frame while playing so a UI commit never takes a
                // refresh slot without checking for a due video frame.
                Some(timers.request_frame(move |_| {
                    let _ = tick.try_update(|n| *n += 1);
                }))
            } else {
                if let Some(schedule) = &schedule {
                    let _ = schedule.send(deadline.flatten());
                }
                None
            }
        } else {
            if let Some(schedule) = &schedule {
                let _ = schedule.send(None);
            }
            None
        };
        if scrub_settled {
            ctrl.on_scrub_frame_settled();
        }
        next_frame
    });

    // Save the last position when leaving the player.
    let api = ctx.api();
    let final_video = ctrl.video.get_value();
    on_cleanup_local(move || {
        drop(effect);
        if let Some(item) = history_item(&final_video, &report, true) {
            std::thread::spawn(move || {
                if let Err(e) = api.save_progress(item) {
                    log::warn!("could not save progress: {e:#}");
                }
            });
        }
    });
    (handle, ctrl)
}

// --- formatting ----------------------------------------------------------------------------------

pub fn format_time(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

pub fn format_speed(speed: f64) -> String {
    if (speed - speed.round()).abs() < 0.01 {
        format!("{}×", speed.round() as i32)
    } else if ((speed * 10.0) - (speed * 10.0).round()).abs() < 0.01 {
        format!("{speed:.1}×")
    } else {
        format!("{speed:.2}×")
    }
}

pub fn format_delay_ms(ms: i64) -> String {
    if ms == 0 {
        return "0.0s".into();
    }
    let secs = ms as f64 / 1000.0;
    let sign = if ms > 0 { "+" } else { "" };
    if ms % 100 == 0 {
        format!("{sign}{secs:.1}s")
    } else if ms % 10 == 0 {
        format!("{sign}{secs:.2}s")
    } else {
        format!("{sign}{secs:.3}s")
    }
}

fn format_bitrate(bps: u64) -> String {
    if bps >= 1_000_000 {
        format!("{:.1} Mbps", bps as f64 / 1_000_000.0)
    } else {
        format!("{} kbps", (bps / 1000).max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtitle_files_are_named_after_their_link_inside_the_cache() {
        let dir = Path::new("/cache");
        let path = |video, link, ext| subtitle_path(dir, video, link, ext);
        let english = path("id", "/api/videos/a/en.srt", Some("srt"));
        assert_eq!(english, path("id", "/api/videos/a/en.srt", Some("srt")));
        assert_ne!(english, path("id", "/api/videos/a/fr.srt", Some("srt")));
        assert_eq!(english.extension().unwrap(), "srt");
        assert_eq!(path("id", "x", None).extension().unwrap(), "ass");
        for odd in [path("/etc/id", "x", None), path("../id", "x", Some("a/../../b"))] {
            assert_eq!(odd.parent(), Some(dir));
        }
    }

    /// Runs against `tools/mock_kyoo.py` on port 8901, started with `--subtitle`.
    #[test]
    #[ignore = "needs tools/mock_kyoo.py running"]
    fn opens_a_video_with_its_details_and_subtitle_files() {
        let api = Api::new(Some("http://127.0.0.1:8901".into()), None);
        api.set_token(Some(api.login("tester", "kyoo").unwrap()));
        let open = |slug| open(&api, slug, None, Arc::new(|| ()), None, PlaybackMode::Auto, false);
        let opened = open("lantern-coast-s1e2").unwrap();
        assert!(opened.settings.is_some());
        assert_eq!(opened.info.chapters[0].kind, "intro");
        assert_eq!(opened.subs.len(), 1);
        assert!(std::fs::metadata(&opened.subs[0].path).unwrap().len() > 0);
        assert!(open("no-such-video").is_err());
    }
}
