//! Videos saved to the Downloads folder: a queue that saves one at a time on a worker thread,
//! and what each video's download is doing, for the buttons that start and show them.

use crate::api::{Api, EmbeddedVideo};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zgui::prelude::*;
use zgui::reactive::{LocalStorage, StoredValue, spawn_detached};

/// What a video's download is doing, by video slug.
#[derive(Clone, Debug, PartialEq)]
pub enum Download {
    /// Waiting for the downloads ahead of it.
    Queued,
    /// Saving: the bytes saved and the size when the server gave one.
    Running {
        done: u64,
        total: Option<u64>,
    },
    Done(PathBuf),
    Failed(String),
}

impl Download {
    pub fn active(&self) -> bool {
        matches!(self, Download::Queued | Download::Running { .. })
    }

    /// How much is saved, from 0 to 1, when that is known.
    pub fn fraction(&self) -> Option<f64> {
        match self {
            Download::Running {
                done,
                total: Some(total),
            } if *total > 0 => Some((*done as f64 / *total as f64).clamp(0.0, 1.0)),
            Download::Done(_) => Some(1.0),
            _ => None,
        }
    }
}

struct Job {
    slug: String,
    path: Option<String>,
    api: Api,
    cancel: Arc<AtomicBool>,
}

/// What the worker says about a job. `cancel` is the job's own flag, which tells it from an
/// earlier, cancelled job for the same video.
struct Event {
    slug: String,
    cancel: Arc<AtomicBool>,
    state: Download,
}

/// The jobs waiting for the worker, shared with it.
#[derive(Default)]
struct Queue {
    jobs: VecDeque<Job>,
    running: bool,
}

#[derive(Clone, Copy)]
pub struct Downloads {
    states: RwSignal<HashMap<String, Download>>,
    cancels: StoredValue<HashMap<String, Arc<AtomicBool>>, LocalStorage>,
    queue: StoredValue<Arc<Mutex<Queue>>, LocalStorage>,
    events: StoredValue<Option<async_channel::Sender<Event>>, LocalStorage>,
}

impl Downloads {
    pub fn new() -> Self {
        Self {
            states: RwSignal::new(HashMap::new()),
            cancels: StoredValue::new_local(HashMap::new()),
            queue: StoredValue::new_local(Arc::default()),
            events: StoredValue::new_local(None),
        }
    }

    /// What `slug`'s download is doing, if it has one. Tracks it.
    pub fn state(self, slug: &str) -> Option<Download> {
        self.states.with(|states| states.get(slug).cloned())
    }

    /// Records a video that an earlier run of the app already saved, so its button shows it.
    pub fn notice_saved(self, video: &EmbeddedVideo) {
        if self
            .states
            .with_untracked(|states| states.contains_key(&video.slug))
        {
            return;
        }
        let Ok(dir) = Api::download_dir() else { return };
        let file = Api::download_path(&dir, &video.slug, video.path.as_deref());
        if file.is_file() {
            self.states.update(|states| {
                states.insert(video.slug.clone(), Download::Done(file));
            });
        }
    }

    /// Queues `video` behind the downloads already running. Does nothing for one already queued,
    /// running or saved.
    pub fn start(self, api: Api, video: &EmbeddedVideo) {
        if self
            .state_untracked(&video.slug)
            .is_some_and(|state| state.active() || matches!(state, Download::Done(_)))
        {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancels.update_value(|cancels| {
            cancels.insert(video.slug.clone(), cancel.clone());
        });
        self.states.update(|states| {
            states.insert(video.slug.clone(), Download::Queued);
        });
        let job = Job {
            slug: video.slug.clone(),
            path: video.path.clone(),
            api,
            cancel,
        };
        let events = self.listen();
        let queue = self.queue.get_value();
        let mut held = queue.lock().unwrap();
        held.jobs.push_back(job);
        if !held.running {
            held.running = true;
            let queue = queue.clone();
            std::thread::Builder::new()
                .name("vyoo-downloads".into())
                .spawn(move || work(&queue, &events))
                .expect("could not start the download thread");
        }
    }

    /// Stops a queued or running download and forgets it.
    pub fn cancel(self, slug: &str) {
        if let Some(cancel) = self.cancels.try_update_value(|c| c.remove(slug)).flatten() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.states.update(|states| {
            states.remove(slug);
        });
    }

    /// Deletes a saved download from disk and forgets it.
    pub fn remove(self, slug: &str) -> std::io::Result<()> {
        if let Some(Download::Done(path)) = self.state_untracked(slug) {
            std::fs::remove_file(path)?;
        }
        self.states.update(|states| {
            states.remove(slug);
        });
        Ok(())
    }

    fn state_untracked(self, slug: &str) -> Option<Download> {
        self.states
            .with_untracked(|states| states.get(slug).cloned())
    }

    /// The channel the worker reports on, and the task on this thread that hears it.
    fn listen(self) -> async_channel::Sender<Event> {
        if let Some(sender) = self.events.get_value() {
            return sender;
        }
        let (sender, receiver) = async_channel::unbounded();
        self.events.set_value(Some(sender.clone()));
        spawn_detached(async move {
            while let Ok(event) = receiver.recv().await {
                self.apply(event);
            }
        });
        sender
    }

    fn apply(self, event: Event) {
        let Event { slug, cancel, state } = event;
        // A cancelled download is already forgotten, and may have been started again since: what
        // the worker says about it after is old news.
        let current = self
            .cancels
            .with_value(|c| c.get(&slug).is_some_and(|held| Arc::ptr_eq(held, &cancel)));
        if !current {
            return;
        }
        if !state.active() {
            self.cancels.update_value(|c| {
                c.remove(&slug);
            });
        }
        self.states.update(|states| {
            states.insert(slug, state);
        });
    }
}

/// Saves the queued videos one after another until there are none left.
fn work(queue: &Mutex<Queue>, events: &async_channel::Sender<Event>) {
    loop {
        let job = {
            let mut held = queue.lock().unwrap();
            match held.jobs.pop_front() {
                Some(job) => job,
                None => {
                    held.running = false;
                    return;
                }
            }
        };
        if job.cancel.load(Ordering::Relaxed) {
            continue;
        }
        let mut last = Instant::now() - Duration::from_secs(1);
        let tell = |state| {
            let _ = events.send_blocking(Event {
                slug: job.slug.clone(),
                cancel: job.cancel.clone(),
                state,
            });
        };
        let result = Api::download_dir().and_then(|dir| {
            job.api.download_video_with(
                &job.slug,
                job.path.as_deref(),
                &dir,
                &job.cancel,
                &mut |done, total| {
                    // A few updates a second is plenty for a progress ring.
                    if last.elapsed() >= Duration::from_millis(200) {
                        last = Instant::now();
                        tell(Download::Running { done, total });
                    }
                },
            )
        });
        tell(result.map_or_else(|e| Download::Failed(format!("{e:#}")), Download::Done));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zgui::reactive::Mounted;

    #[test]
    fn a_cancelled_download_does_not_speak_for_the_one_started_after_it() {
        zgui::reactive::install().ok();
        let window = Mounted::new();
        window.with(|| {
            let downloads = Downloads::new();
            let queue = || {
                let cancel = Arc::new(AtomicBool::new(false));
                downloads.cancels.update_value(|c| {
                    c.insert("a".into(), cancel.clone());
                });
                downloads.states.update(|s| {
                    s.insert("a".into(), Download::Queued);
                });
                cancel
            };
            let say = |cancel: &Arc<AtomicBool>, state| {
                downloads.apply(Event {
                    slug: "a".into(),
                    cancel: cancel.clone(),
                    state,
                });
            };
            let first = queue();
            downloads.cancel("a");
            assert!(first.load(Ordering::Relaxed));
            let second = queue();

            say(&first, Download::Failed("The download was cancelled".into()));
            assert_eq!(downloads.state_untracked("a"), Some(Download::Queued));
            let running = Download::Running { done: 1, total: None };
            say(&second, running.clone());
            assert_eq!(downloads.state_untracked("a"), Some(running));

            // The replacement can still be cancelled.
            downloads.cancel("a");
            assert!(second.load(Ordering::Relaxed));
            say(&second, Download::Done("a.mkv".into()));
            assert_eq!(downloads.state_untracked("a"), None);
        });
    }
}
