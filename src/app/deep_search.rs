//! Find a file anywhere below the current folder: a search query starting
//! with `@` (`/@main.rs`).
//!
//! `/` filters only the current folder. With `@` first, the query is matched
//! against every path below it instead, so a file deep in a tree is one search
//! away rather than a walk up and an `!fzf` whose pick Trail then ignored.
//! Settled in `docs/upcoming_features.md` §2.39:
//!
//! - the tree is walked on the blocking pool, and matches stream into the list
//!   as they are found (invariant 1), so a large tree never holds a keystroke;
//! - the walk is `ignore`'s, ripgrep's walker: what `.gitignore` excludes, and
//!   hidden entries unless hidden files are shown, are skipped, so
//!   `node_modules` and `.git` do not drown the list;
//! - matching is `nucleo`'s, the same as `/`, run on its own two threads;
//! - [`MAX_ENTRIES`] caps the walk, so a search from a drive's root ends;
//! - `Enter` goes to the pick's folder and selects it, as a jump, so `U`
//!   returns.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

use nucleo::pattern::{CaseMatching, Normalization};
use nucleo::{Config, Nucleo};
use tokio::sync::mpsc::Sender;

use crate::app::state::{Entry, EntryKind};
use crate::workers::WorkerMsg;

/// The most paths one search walks.
pub const MAX_ENTRIES: usize = 200_000;

/// The most matches shown at once; more are counted, not listed.
pub const SHOWN: u32 = 500;

/// One path found below the root.
#[derive(Debug, Clone)]
struct Found {
    /// The path relative to the root, with `/` between parts, as listed and
    /// matched.
    relative: String,
    /// The full path.
    path: PathBuf,
    /// Whether it is a folder.
    is_dir: bool,
}

/// A deep search in progress: the walk feeding the matcher, and the matcher.
pub struct DeepSearch {
    root: PathBuf,
    show_hidden: bool,
    nucleo: Nucleo<Found>,
    needle: String,
    cancel: Arc<AtomicBool>,
    walking: Arc<AtomicBool>,
    scanned: Arc<AtomicUsize>,
    capped: Arc<AtomicBool>,
    waker: Arc<Waker>,
}

/// The least time between two wake-ups while the walk runs, so the event loop
/// has time to read keys between them.
const WAKE_EVERY_MS: u64 = 50;

/// `Waker::last_ms` before the first tick: the first wake-up is never too soon.
const NEVER: u64 = u64::MAX;

/// Wakes the event loop with [`WorkerMsg::DeepSearchTick`], at most one queued
/// at a time and, while the walk runs, at most one per [`WAKE_EVERY_MS`].
struct Waker {
    tx: Option<Sender<WorkerMsg>>,
    /// A tick is queued and not yet taken.
    queued: AtomicBool,
    /// When the last tick was sent, in milliseconds since `born`.
    last_ms: AtomicU64,
    born: Instant,
    walking: Arc<AtomicBool>,
}

impl Waker {
    fn new(tx: Option<Sender<WorkerMsg>>, walking: Arc<AtomicBool>) -> Waker {
        Waker {
            tx,
            queued: AtomicBool::new(false),
            last_ms: AtomicU64::new(NEVER),
            born: Instant::now(),
            walking,
        }
    }

    /// Queues a tick unless one is queued already. Unless `force`, a wake-up
    /// too soon after the last one is dropped while the walk runs: the next
    /// path pushed, or the walk's end, wakes the loop again. Once the walk has
    /// ended the matcher's own wake-ups always pass, so its last result shows.
    fn wake(&self, force: bool) {
        let Some(tx) = &self.tx else { return };
        let now = u64::try_from(self.born.elapsed().as_millis()).unwrap_or(u64::MAX);
        let last = self.last_ms.load(Ordering::Relaxed);
        let too_soon = last != NEVER && now.saturating_sub(last) < WAKE_EVERY_MS;
        if !force && too_soon && self.walking.load(Ordering::Relaxed) {
            return;
        }
        if self.queued.swap(true, Ordering::AcqRel) {
            return;
        }
        self.last_ms.store(now, Ordering::Relaxed);
        // Only the walk's own thread forces, from the blocking pool, where
        // waiting for room is allowed: its last tick must not be lost.
        let sent = if force {
            tx.blocking_send(WorkerMsg::DeepSearchTick).is_ok()
        } else {
            tx.try_send(WorkerMsg::DeepSearchTick).is_ok()
        };
        if !sent {
            self.queued.store(false, Ordering::Release);
        }
    }

    /// The queued tick has been taken: the next wake-up may queue another.
    fn taken(&self) {
        self.queued.store(false, Ordering::Release);
    }
}

impl std::fmt::Debug for DeepSearch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeepSearch")
            .field("root", &self.root)
            .field("needle", &self.needle)
            .field("scanned", &self.scanned.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

impl Drop for DeepSearch {
    fn drop(&mut self) {
        // The walk checks this between entries and stops.
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl DeepSearch {
    /// Starts walking `root`. Each batch of paths found wakes the event loop
    /// through `wake` with [`WorkerMsg::DeepSearchTick`]. Without a runtime, as
    /// in tests, the walk runs to the end before this returns.
    fn start(root: PathBuf, show_hidden: bool, wake: Option<Sender<WorkerMsg>>) -> DeepSearch {
        let walking = Arc::new(AtomicBool::new(true));
        let waker = Arc::new(Waker::new(wake, walking.clone()));
        let notify_waker = waker.clone();
        // Nucleo calls this for every path pushed as well as when its matcher
        // finishes, so it is throttled: unthrottled, a walk queued a wake-up
        // per path and the event loop, which drains the queue before it reads
        // a key, ignored the keyboard until the walk ended.
        let notify: Arc<dyn Fn() + Send + Sync> = Arc::new(move || notify_waker.wake(false));
        let nucleo = Nucleo::new(Config::DEFAULT.match_paths(), notify, Some(2), 1);
        let search = DeepSearch {
            root: root.clone(),
            show_hidden,
            nucleo,
            needle: String::new(),
            cancel: Arc::new(AtomicBool::new(false)),
            walking,
            scanned: Arc::new(AtomicUsize::new(0)),
            capped: Arc::new(AtomicBool::new(false)),
            waker: waker.clone(),
        };
        let walk = Walk {
            root,
            show_hidden,
            injector: search.nucleo.injector(),
            cancel: search.cancel.clone(),
            walking: search.walking.clone(),
            scanned: search.scanned.clone(),
            capped: search.capped.clone(),
            waker,
        };
        match tokio::runtime::Handle::try_current() {
            Ok(runtime) => {
                runtime.spawn_blocking(move || walk.run());
            }
            Err(_) => walk.run(),
        }
        search
    }

    /// Matches against `needle` from now on.
    fn set_needle(&mut self, needle: &str) {
        // Typing on only narrows the matches, which nucleo can do faster.
        let append = !self.needle.is_empty() && needle.starts_with(self.needle.as_str());
        self.nucleo
            .pattern
            .reparse(0, needle, CaseMatching::Smart, Normalization::Smart, append);
        self.needle = needle.to_owned();
    }

    /// Lets the matcher catch up, waiting at most `ms` milliseconds. Returns
    /// whether the matches changed.
    fn tick(&mut self, ms: u64) -> bool {
        self.nucleo.tick(ms).changed
    }

    /// The best [`SHOWN`] matches, as entries the list can show: the name is
    /// the path below the root.
    fn results(&self) -> Vec<Entry> {
        let snapshot = self.nucleo.snapshot();
        let shown = snapshot.matched_item_count().min(SHOWN);
        snapshot
            .matched_items(0..shown)
            .map(|item| {
                let found = item.data;
                Entry {
                    path: found.path.clone(),
                    file_name: found.relative.clone(),
                    kind: if found.is_dir {
                        EntryKind::Dir
                    } else {
                        EntryKind::File
                    },
                    is_hidden: false,
                    metadata: None,
                    git_status: None,
                    is_text: None,
                }
            })
            .collect()
    }

    /// The status bar's account of the search: `12 of 4 302` while it walks
    /// adds `…`, and a capped walk says where it stopped.
    pub fn summary(&self) -> String {
        let matched = u64::from(self.nucleo.snapshot().matched_item_count());
        let scanned = self.scanned.load(Ordering::Relaxed) as u64;
        let group = crate::actions::deletion::group;
        let mut text = format!("{} of {}", group(matched), group(scanned));
        if self.walking.load(Ordering::Relaxed) {
            text.push('…');
        } else if self.capped.load(Ordering::Relaxed) {
            text.push_str(&format!(" (stopped at {})", group(MAX_ENTRIES as u64)));
        }
        text
    }

    /// Whether the walk is still going.
    pub fn is_walking(&self) -> bool {
        self.walking.load(Ordering::Relaxed)
    }
}

/// The walk, owned by the thread that runs it.
struct Walk {
    root: PathBuf,
    show_hidden: bool,
    injector: nucleo::Injector<Found>,
    cancel: Arc<AtomicBool>,
    walking: Arc<AtomicBool>,
    scanned: Arc<AtomicUsize>,
    capped: Arc<AtomicBool>,
    waker: Arc<Waker>,
}

impl Walk {
    fn run(self) {
        let walker = ignore::WalkBuilder::new(&self.root)
            .hidden(!self.show_hidden)
            .git_ignore(true)
            .git_exclude(true)
            .git_global(true)
            .ignore(true)
            .parents(true)
            // `.gitignore` is honoured outside a repository too.
            .require_git(false)
            .build();
        for entry in walker {
            if self.cancel.load(Ordering::Relaxed) {
                break;
            }
            let Ok(entry) = entry else { continue };
            if entry.depth() == 0 {
                continue;
            }
            if self.scanned.load(Ordering::Relaxed) >= MAX_ENTRIES {
                self.capped.store(true, Ordering::Relaxed);
                break;
            }
            let Some(relative) = relative(entry.path(), &self.root) else {
                continue;
            };
            let found = Found {
                relative,
                path: entry.path().to_path_buf(),
                is_dir: entry.file_type().is_some_and(|t| t.is_dir()),
            };
            self.injector.push(found, |found, columns| {
                columns[0] = found.relative.as_str().into();
            });
            self.scanned.fetch_add(1, Ordering::Relaxed);
        }
        self.walking.store(false, Ordering::Relaxed);
        if !self.cancel.load(Ordering::Relaxed) {
            self.waker.wake(true);
        }
    }
}

/// `path` below `root`, with `/` between its parts on every platform.
fn relative(path: &Path, root: &Path) -> Option<String> {
    let below = path.strip_prefix(root).ok()?;
    let parts: Vec<String> = below
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Drops a finished search on the blocking pool. Dropping nucleo waits for its
/// matcher threads to stop, up to a second, which the UI thread must not.
fn discard(search: Option<DeepSearch>) {
    let Some(search) = search else { return };
    // Tell the walk to stop now, not when the drop gets to it.
    search.cancel.store(true, Ordering::Relaxed);
    match tokio::runtime::Handle::try_current() {
        Ok(runtime) => {
            runtime.spawn_blocking(move || drop(search));
        }
        Err(_) => drop(search),
    }
}

/// The deep search slot on `AppState`: the channel searches wake the event
/// loop on, and the search running, if any.
#[derive(Debug, Default)]
pub struct DeepSlot {
    sender: Option<Sender<WorkerMsg>>,
    active: Option<DeepSearch>,
}

impl DeepSlot {
    /// Connects the worker channel. Until then the walk runs to completion
    /// inline, which only tests do.
    pub fn attach(&mut self, sender: Sender<WorkerMsg>) {
        self.sender = Some(sender);
    }

    /// The search running, if any.
    pub fn active(&self) -> Option<&DeepSearch> {
        self.active.as_ref()
    }

    /// Stops the search, if one is running.
    pub fn stop(&mut self) {
        discard(self.active.take());
    }

    /// Matches `needle` below `root`, starting (or restarting) the walk when
    /// the root or the hidden-file setting changed, and returns the best
    /// matches so far.
    pub fn query(&mut self, root: &Path, show_hidden: bool, needle: &str) -> Vec<Entry> {
        // `map_or` rather than `is_none_or`, which is newer than the crate's
        // minimum Rust version.
        let stale = self
            .active
            .as_ref()
            .map_or(true, |s| s.root != root || s.show_hidden != show_hidden);
        if stale {
            discard(self.active.take());
            self.active = Some(DeepSearch::start(
                root.to_path_buf(),
                show_hidden,
                self.sender.clone(),
            ));
        }
        let Some(search) = self.active.as_mut() else {
            return Vec::new();
        };
        search.set_needle(needle);
        // Without a channel nothing will wake the loop later, so wait here
        // for the matcher to finish; with one, a short wait is enough.
        let wait = if self.sender.is_some() { 5 } else { 2_000 };
        search.tick(wait);
        search.results()
    }

    /// Takes the matcher's progress after a wake-up. Returns the new matches
    /// when they changed.
    pub fn refresh(&mut self) -> Option<Vec<Entry>> {
        let search = self.active.as_mut()?;
        search.waker.taken();
        // No wait: the matcher wakes the loop again when it finishes.
        let changed = search.tick(0);
        (changed || !search.is_walking()).then(|| search.results())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_below_the_root_use_slashes() {
        let root = Path::new("root");
        assert_eq!(
            relative(&root.join("a").join("b.txt"), root).as_deref(),
            Some("a/b.txt")
        );
        assert_eq!(relative(root, root), None);
    }

    #[test]
    fn a_walk_wakes_the_loop_rarely_not_once_per_path() {
        let (tx, mut rx) = tokio::sync::mpsc::channel(1_000);
        let walking = Arc::new(AtomicBool::new(true));
        let waker = Waker::new(Some(tx), walking.clone());
        let mut queued = || std::iter::from_fn(|| rx.try_recv().ok()).count();

        // Nucleo calls notify once per path pushed.
        for _ in 0..10_000 {
            waker.wake(false);
        }
        assert_eq!(queued(), 1, "one tick queued for the whole burst");

        // Taken, but too soon for another while the walk runs.
        waker.taken();
        waker.wake(false);
        assert_eq!(queued(), 0);

        // The walk's end always gets through.
        waker.wake(true);
        assert_eq!(queued(), 1);

        // After the walk, the matcher's wake-ups are not held back.
        waker.taken();
        walking.store(false, Ordering::Relaxed);
        waker.wake(false);
        assert_eq!(queued(), 1);
    }

    #[test]
    fn a_deep_file_is_found_and_ignored_folders_are_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let deep = dir.path().join("src").join("app").join("deep");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("needle_file.rs"), b"").unwrap();
        let skipped = dir.path().join("node_modules").join("pkg");
        std::fs::create_dir_all(&skipped).unwrap();
        std::fs::write(skipped.join("needle_file.rs"), b"").unwrap();
        std::fs::write(dir.path().join(".gitignore"), b"node_modules/\n").unwrap();

        let mut slot = DeepSlot::default();
        let found = slot.query(dir.path(), false, "needle");
        let names: Vec<&str> = found.iter().map(|e| e.file_name.as_str()).collect();
        assert_eq!(names, vec!["src/app/deep/needle_file.rs"]);
        let summary = slot.active().unwrap().summary();
        assert!(summary.starts_with("1 of "), "{summary}");
    }
}
