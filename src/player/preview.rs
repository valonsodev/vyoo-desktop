//! Seek-bar thumbnails. The server's own sprite sheet answers a moving pointer at once, when the
//! server has one for the video; otherwise, and for the exact frame once the pointer rests, a
//! second decoder on its own thread reads the same stream (with the session's headers) and
//! renders small frames on the player's GPU device. With hardware
//! decoding the pixels never leave the GPU; they are imported into the UI's wgpu device and shown
//! on a second zgui surface.
use std::{
    sync::{Arc, Weak},
    time::Duration,
};
use videox::{
    DecodePath, Player,
    thumbnail::{
        Precision, RequestId, Thumbnail, ThumbnailCache, ThumbnailDecoder, ThumbnailRequest,
        ThumbnailWorker,
    },
};
use super::sprites::{self, Pending};
use std::collections::HashMap;
use videox_wgpu::wgpu30::{Output, wgpu};
use zgui::prelude::*;
use zgui::reactive::{LocalStorage, StoredValue};
use zgui::surface::SurfaceHandle;
use zgui::view::time::TimeoutHandle;

/// How long the pointer rests before the keyframe preview is replaced by the exact frame.
const REFINE_DELAY: Duration = Duration::from_millis(250);
/// Thumbnails kept by keyframe. Each is about 130 KB of video memory at the default size, and a
/// keyframe already seen comes back without touching the network.
const CACHE_SIZE: usize = 96;

type Texture = Arc<wgpu::Texture>;
type Wake = Arc<dyn Fn() + Send + Sync>;

struct Session {
    worker: ThumbnailWorker<Thumbnail<Texture>>,
    cache: ThumbnailCache<Texture>,
    warmup: RequestId,
}

impl Session {
    fn start(decoder: ThumbnailDecoder, wake: Wake) -> anyhow::Result<Self> {
        let cache = ThumbnailCache::new(CACHE_SIZE);
        let mut worker = decoder.into_cached_worker(&cache, move || wake())?;
        // An ordinary request opens the stream and warms the codec and renderer off the UI thread.
        let warmup = worker.request(ThumbnailRequest::default())?;
        Ok(Self {
            worker,
            cache,
            warmup,
        })
    }

    fn import(&self, image: Thumbnail<Texture>, output: &Output) -> anyhow::Result<Texture> {
        image.import(&self.cache, |frame| {
            if frame.path() != DecodePath::Hardware {
                log::info!("thumbnail took a CPU path: {frame:?}, {:?}", frame.cost);
            }
            // Queue submissions stay on the UI thread, like the main video's.
            output.texture(frame).map(Arc::new)
        })
    }
}

struct State {
    video: Option<videox::VideoTrackId>,
    /// Whether a decoder was started for `video`. Not before the stream is known to be
    /// seekable, which can be a while after the player opens.
    started: bool,
    wake: Wake,
    session: Option<Session>,
    timers: Option<Timers>,
    refine: Option<TimeoutHandle>,
    /// The texture on the surface, so the same one is not presented twice.
    displayed: Weak<wgpu::Texture>,
    /// The server's thumbnails for this video, once fetched.
    sprites: Option<Pending>,
    /// Tiles made into textures, by cue.
    tiles: HashMap<usize, Texture>,
    /// The tile the pointer is over, for the next poll to present.
    wanted_tile: Option<usize>,
}

/// Hover state and the preview surface for the seek bar.
#[derive(Clone, Copy)]
pub struct Preview {
    state: StoredValue<State, LocalStorage>,
    /// Fraction of the timeline and position in seconds under the pointer.
    pub hover: RwSignal<Option<(f64, f64)>>,
    /// Pixel size of the image on the surface, once one is shown.
    pub size: RwSignal<Option<(u32, u32)>>,
    pub surface: StoredValue<SurfaceHandle, LocalStorage>,
}

impl Preview {
    pub fn new(wake: Wake) -> Self {
        Self {
            state: StoredValue::new_local(State {
                video: None,
                started: false,
                wake,
                session: None,
                timers: Timers::current(),
                refine: None,
                displayed: Weak::new(),
                sprites: None,
                tiles: HashMap::new(),
                wanted_tile: None,
            }),
            hover: RwSignal::new(None),
            size: RwSignal::new(None),
            surface: StoredValue::new_local(SurfaceHandle::new(Default::default())),
        }
    }

    /// Uses the server's thumbnails, once they arrive, to answer hovering before any decode.
    pub fn set_sprites(self, pending: Pending) {
        self.state.update_value(|state| {
            state.sprites = Some(pending);
            state.tiles.clear();
        });
    }

    /// Drops the decoder and cache, for example after losing the GPU device. The next
    /// [`poll`](Self::poll) starts a new one.
    pub fn reset(self) {
        self.hide();
        self.state.update_value(|state| {
            state.tiles.clear();
            state.video = None;
            state.started = false;
            state.session = None;
        });
    }

    pub fn hide(self) {
        if self.hover.get_untracked().is_some() {
            self.hover.set(None);
        }
        if self.size.get_untracked().is_some() {
            self.size.set(None);
        }
        self.state.update_value(|state| {
            state.refine = None;
            state.wanted_tile = None;
            state.displayed = Weak::new();
            if let Some(session) = &mut state.session {
                session.worker.cancel();
            }
        });
    }

    /// Shows the frame at `seconds`. Hovering never seeks the player.
    pub fn show(self, fraction: f64, seconds: f64) {
        if self.hover.get_untracked() == Some((fraction, seconds)) {
            return;
        }
        self.hover.set(Some((fraction, seconds)));
        self.request(Duration::from_secs_f64(seconds));
    }

    fn request(self, position: Duration) {
        let request = ThumbnailRequest::at(position);
        self.state.update_value(|state| {
            let tile = state
                .sprites
                .as_ref()
                .and_then(|pending| pending.lock().unwrap().clone())
                .and_then(|sprites| sprites.find(position.as_secs_f64()));
            if let Some(tile) = tile {
                // The poll that presents it has the GPU output this does not.
                state.wanted_tile = Some(tile);
                (state.wake)();
            }
            let Some(session) = &mut state.session else {
                return;
            };
            // With a tile on screen a keyframe decode adds nothing but network reads.
            if tile.is_none()
                && let Err(e) = session.worker.request(request)
            {
                log::warn!("thumbnail request failed: {e:#}");
                return;
            }
            if tile.is_some() {
                session.worker.cancel();
            }
            state.refine = state.timers.as_ref().map(|timers| {
                timers.set_timeout(REFINE_DELAY, move || {
                    self.state.try_update_value(|state| {
                        if let Some(session) = &mut state.session {
                            let _ = session.worker.request(request.accurate());
                        }
                    });
                })
            });
        });
    }

    /// Puts a texture on the surface unless it is already there.
    fn present(self, state: &mut State, texture: &Texture) {
        let displayed = Arc::downgrade(texture);
        if state.displayed.ptr_eq(&displayed) {
            return;
        }
        state.displayed = displayed;
        let size = Some((texture.width(), texture.height()));
        self.surface.with_value(|surface| surface.present(texture.clone()));
        if self.size.get_untracked() != size {
            self.size.set(size);
        }
    }

    /// Presents the sprite tile the pointer asked for, making its texture the first time.
    fn present_tile(self, state: &mut State, output: &Output) {
        let Some(index) = state.wanted_tile.take() else { return };
        if self.hover.get_untracked().is_none() {
            return;
        }
        let texture = match state.tiles.get(&index) {
            Some(texture) => texture.clone(),
            None => {
                let Some(sprites) = state
                    .sprites
                    .as_ref()
                    .and_then(|pending| pending.lock().unwrap().clone())
                else {
                    return;
                };
                let texture = Arc::new(tile_texture(output, &sprites, index));
                if state.tiles.len() >= CACHE_SIZE {
                    state.tiles.clear();
                }
                state.tiles.insert(index, texture.clone());
                texture
            }
        };
        self.present(state, &texture);
    }

    /// Starts the decoder for the current video track and presents finished thumbnails.
    /// Call from the player's render effect, which the worker wakes.
    pub fn poll(self, player: &Player, output: &Output) {
        let video = player.selection().video;
        let ready = player.info().seekable && player.info().duration.is_some();
        let changed = self.state.with_value(|s| s.video) != Some(video);
        // The player learns whether it can seek only once the stream is open: until then the
        // decoder waits, and starts on the first poll after, rather than on the next track.
        if changed || (ready && !self.state.with_value(|s| s.started)) {
            if changed && self.size.get_untracked().is_some() {
                self.size.set(None);
            }
            self.state.update_value(|state| {
                state.refine = None;
                state.video = Some(video);
                state.started = ready;
                state.session = None;
                if ready {
                    match Session::start(player.thumbnails().build(), state.wake.clone()) {
                        Ok(session) => state.session = Some(session),
                        Err(e) => log::warn!("cannot start the thumbnail decoder: {e:#}"),
                    }
                }
            });
            if let Some((_, seconds)) = self.hover.get_untracked() {
                self.request(Duration::from_secs_f64(seconds));
            }
        }
        self.state.update_value(|state| {
            self.present_tile(state, output);
            let Some(session) = &mut state.session else {
                return;
            };
            let Some(done) = session.worker.poll() else {
                return;
            };
            let current = self
                .hover
                .get_untracked()
                .map(|(_, t)| videox::Timestamp::from(Duration::from_secs_f64(t)));
            let exact = done.request.precision == Precision::Accurate;
            if exact && current != Some(done.request.position) {
                return;
            }
            let texture = match done
                .result
                .map_err(anyhow::Error::from)
                .and_then(|image| session.import(image, output))
            {
                Ok(texture) => texture,
                Err(e) => {
                    log::warn!("thumbnail failed: {e:#}");
                    return;
                }
            };
            // Fast results may land while the pointer moves; show them as progress, but never
            // flash the warm-up frame on hover.
            if current.is_none()
                || (done.id == session.warmup && current != Some(done.request.position))
            {
                return;
            }
            self.present(state, &texture);
        });
    }
}

/// Uploads one sprite tile in the format the decoder's SDR frames use.
fn tile_texture(output: &Output, sprites: &sprites::Sprites, index: usize) -> wgpu::Texture {
    let (width, height, texels) = sprites.tile(index);
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = output.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("thumbnail sprite"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    output.queue().write_texture(
        texture.as_image_copy(),
        &texels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: None,
        },
        size,
    );
    texture
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{rc::Rc, sync::mpsc};
    use zgui::reactive::{Mounted, install};
    use zgui_view::{HostHandle, provide_host, stub::StubHost};

    const FIXTURE: &str = "../../videox/fixtures/thumbnail.mp4";

    #[test]
    #[ignore = "generate ../../videox/fixtures with cargo xtask fixtures"]
    fn hover_reuses_textures_refines_and_cancels_without_seeking() {
        install().unwrap();
        let host = Rc::new(StubHost::default());
        let root = Mounted::new();
        let (tx, rx) = mpsc::channel();
        let player = Player::builder(FIXTURE).audio(false).open().unwrap();
        let (device, queue) = wgpu::Device::noop(&Default::default());
        let output = Output::attach(&device, &queue);
        let preview = root.with(|| {
            provide_host(HostHandle::from_rc(host.clone()));
            Preview::new(Arc::new(move || {
                let _ = tx.send(());
            }))
        });
        let finish = || {
            rx.recv_timeout(Duration::from_secs(5)).unwrap();
            preview.poll(&player, &output);
        };
        let displayed = || {
            preview
                .state
                .with_value(|s| s.displayed.upgrade().unwrap())
        };
        // Warm-up completes without showing anything.
        preview.poll(&player, &output);
        finish();
        assert_eq!(preview.size.get_untracked(), None);

        preview.show(0.3, 1.2);
        finish();
        assert!(preview.size.get_untracked().is_some());
        let first = displayed();
        // Same keyframe: the cached texture comes back.
        host.advance(Duration::from_millis(200));
        preview.show(0.4, 1.6);
        finish();
        assert!(Arc::ptr_eq(&first, &displayed()));
        // The refine timer restarted on the last move and has not fired yet.
        host.advance(Duration::from_millis(100));
        assert_eq!(host.live_timers(), 1);
        assert!(rx.try_recv().is_err());
        host.advance(Duration::from_millis(150));
        finish();
        assert!(!Arc::ptr_eq(&first, &displayed()));
        assert_eq!(player.position(), videox::Timestamp::ZERO);
        assert!(!player.is_playing());

        preview.hide();
        assert_eq!(host.live_timers(), 0);
        host.advance(REFINE_DELAY);
        assert!(rx.try_recv().is_err());
        assert_eq!(preview.size.get_untracked(), None);
        preview.reset();
        assert!(preview.state.with_value(|s| s.session.is_none()));
        root.unmount();
    }
}
