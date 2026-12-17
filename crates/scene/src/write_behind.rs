//! Saves written on another thread, so a slow card write doesn't hold up a
//! frame. On an Old 3DS XL one autosave took 119 ms of SD work (tmp file,
//! fsync, FAT renames), all inside one frame (docs/perf.md). The 3DS backend
//! wraps its SD card in a [`WriteBehind`] whose thread runs on the second
//! CPU core, which the game otherwise leaves idle.
//!
//! What the game sees stays the same as with direct writes: a slot reads back
//! what was last written to it, at once, whether or not the card has it yet.
//! [`Storage::flushed`] says when the card has caught up, and whether every
//! write landed; the corner notice waits on it before it says "Game saved".
//! A write that failed stays in memory and is tried again with the next one.

use platform::{ReadError, Storage};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::Builder;

/// Waits for a started thread to end.
pub type Join = Box<dyn FnOnce() + Send>;

/// A [`Storage`] that hands writes to a thread of its own.
pub struct WriteBehind {
    shared: Arc<Shared>,
    worker: Option<Join>,
}

struct Shared {
    state: Mutex<State>,
    /// Signalled when work is queued, when a write finishes, and on stop.
    changed: Condvar,
    /// The backend itself; the thread holds it while it writes.
    inner: Mutex<Box<dyn Storage + Send>>,
}

#[derive(Default)]
struct State {
    /// The newest bytes of each slot written or read since start.
    files: BTreeMap<String, File>,
    /// Slots waiting for the thread, oldest first, each at most once.
    queue: VecDeque<String>,
    /// The thread is writing a slot now.
    busy: bool,
    stop: bool,
}

struct File {
    data: Arc<[u8]>,
    /// Bumped on every write, so a finished write only marks the file clean
    /// if nothing newer came in meanwhile.
    version: u64,
    /// The card doesn't hold `data` yet (queued, being written, or failed).
    dirty: bool,
}

impl WriteBehind {
    /// Starts the writing thread with `spawn`, which runs the job it's given
    /// on a new thread and returns how to wait for that thread (the 3DS
    /// backend starts it on the second core). If `spawn` returns `None`,
    /// writes go straight to `inner` as before.
    pub fn new(
        inner: Box<dyn Storage + Send>,
        spawn: impl FnOnce(Box<dyn FnOnce() + Send>) -> Option<Join>,
    ) -> WriteBehind {
        let shared = Arc::new(Shared {
            state: Mutex::new(State::default()),
            changed: Condvar::new(),
            inner: Mutex::new(inner),
        });
        let worker = {
            let shared = shared.clone();
            spawn(Box::new(move || run(&shared)))
        };
        WriteBehind { shared, worker }
    }

    /// [`WriteBehind::new`] with a standard thread from `builder`.
    pub fn on_thread(inner: Box<dyn Storage + Send>, builder: Builder) -> WriteBehind {
        WriteBehind::new(inner, |job| {
            let handle = builder.spawn(job).ok()?;
            Some(Box::new(move || {
                let _ = handle.join();
            }) as Join)
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.shared.state)
    }

    fn inner(&self) -> MutexGuard<'_, Box<dyn Storage + Send>> {
        lock(&self.shared.inner)
    }

    /// Waits until the thread has nothing left to do (failed slots stay dirty).
    fn wait_idle(&self) {
        let mut st = self.state();
        while st.busy || !st.queue.is_empty() {
            st = wait(&self.shared.changed, st);
        }
    }
}

fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn wait<'a, T>(c: &Condvar, g: MutexGuard<'a, T>) -> MutexGuard<'a, T> {
    c.wait(g).unwrap_or_else(|e| e.into_inner())
}

/// The writing thread: one queued slot at a time, its newest bytes.
fn run(shared: &Shared) {
    loop {
        let (slot, data, version) = {
            let mut st = lock(&shared.state);
            loop {
                if let Some(slot) = st.queue.pop_front() {
                    let Some(f) = st.files.get(&slot) else {
                        continue;
                    };
                    let job = (slot, f.data.clone(), f.version);
                    st.busy = true;
                    break job;
                }
                if st.stop {
                    return;
                }
                st = wait(&shared.changed, st);
            }
        };
        let ok = lock(&shared.inner).write(&slot, &data);
        let mut st = lock(&shared.state);
        st.busy = false;
        if ok {
            if let Some(f) = st.files.get_mut(&slot) {
                if f.version == version {
                    f.dirty = false;
                }
            }
        }
        drop(st);
        shared.changed.notify_all();
    }
}

impl Storage for WriteBehind {
    fn read(&self, slot: &str) -> Result<Option<Vec<u8>>, ReadError> {
        if let Some(f) = self.state().files.get(slot) {
            return Ok(Some(f.data.to_vec()));
        }
        let read = self.inner().read(slot)?;
        if let Some(bytes) = &read {
            // Kept, so the next autosave's check needn't read the card again.
            self.state().files.entry(slot.into()).or_insert(File {
                data: bytes.as_slice().into(),
                version: 0,
                dirty: false,
            });
        }
        Ok(read)
    }

    fn read_backup(&self, slot: &str) -> Result<Option<Vec<u8>>, ReadError> {
        // The backup moves while a write of its slot runs.
        self.wait_idle();
        self.inner().read_backup(slot)
    }

    fn restore_backup(&mut self, slot: &str) -> bool {
        self.wait_idle();
        self.state().files.remove(slot);
        self.inner().restore_backup(slot)
    }

    fn write(&mut self, slot: &str, data: &[u8]) -> bool {
        if self.worker.is_none() {
            return self.inner().write(slot, data);
        }
        let mut st = self.state();
        let f = st.files.entry(slot.into()).or_insert(File {
            data: Arc::from([]),
            version: 0,
            dirty: false,
        });
        f.data = data.into();
        f.version += 1;
        f.dirty = true;
        // Slots that failed before go again, ahead of this one.
        let retry: Vec<String> = st
            .files
            .iter()
            .filter(|(k, f)| f.dirty && k.as_str() != slot)
            .map(|(k, _)| k.clone())
            .collect();
        for k in retry.into_iter().chain([slot.to_string()]) {
            if !st.queue.contains(&k) {
                st.queue.push_back(k);
            }
        }
        drop(st);
        self.shared.changed.notify_all();
        true
    }

    fn delete(&mut self, slot: &str) {
        {
            let mut st = self.state();
            st.files.remove(slot);
            st.queue.retain(|k| k != slot);
        }
        self.wait_idle();
        self.inner().delete(slot);
    }

    fn flushed(&mut self) -> Option<bool> {
        let st = self.state();
        if st.busy || !st.queue.is_empty() {
            return None;
        }
        Some(st.files.values().all(|f| !f.dirty))
    }

    fn flush(&mut self) -> bool {
        self.wait_idle();
        self.flushed().unwrap_or(false)
    }
}

impl Drop for WriteBehind {
    fn drop(&mut self) {
        self.state().stop = true;
        self.shared.changed.notify_all();
        if let Some(join) = self.worker.take() {
            // Everything queued is written first.
            join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Files in memory; writes wait while `hold` is set and fail while
    /// `fail` is set.
    #[derive(Clone, Default)]
    struct Card {
        files: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
        hold: Arc<AtomicBool>,
        fail: Arc<AtomicBool>,
        writes: Arc<Mutex<Vec<String>>>,
    }

    impl Storage for Card {
        fn read(&self, slot: &str) -> Result<Option<Vec<u8>>, ReadError> {
            Ok(lock(&self.files).get(slot).cloned())
        }
        fn write(&mut self, slot: &str, data: &[u8]) -> bool {
            while self.hold.load(Ordering::SeqCst) {
                std::thread::yield_now();
            }
            lock(&self.writes).push(slot.into());
            if self.fail.load(Ordering::SeqCst) {
                return false;
            }
            lock(&self.files).insert(slot.into(), data.to_vec());
            true
        }
        fn delete(&mut self, slot: &str) {
            lock(&self.files).remove(slot);
        }
    }

    fn behind(card: &Card) -> WriteBehind {
        WriteBehind::on_thread(Box::new(card.clone()), Builder::new())
    }

    #[test]
    fn reads_see_a_write_before_the_card_has_it() {
        let card = Card::default();
        card.hold.store(true, Ordering::SeqCst);
        let mut w = behind(&card);
        assert!(w.write("game0", b"new"));
        assert_eq!(w.read("game0").unwrap().as_deref(), Some(&b"new"[..]));
        assert_eq!(w.flushed(), None);
        assert_eq!(card.read("game0").unwrap(), None);
        card.hold.store(false, Ordering::SeqCst);
        assert!(w.flush());
        assert_eq!(w.flushed(), Some(true));
        assert_eq!(card.read("game0").unwrap().as_deref(), Some(&b"new"[..]));
    }

    #[test]
    fn writes_land_in_order_and_only_the_newest_bytes() {
        let card = Card::default();
        card.hold.store(true, Ordering::SeqCst);
        let mut w = behind(&card);
        w.write("game0", b"a");
        w.write("current", b"0");
        w.write("game0", b"b");
        card.hold.store(false, Ordering::SeqCst);
        assert!(w.flush());
        assert_eq!(card.read("game0").unwrap().as_deref(), Some(&b"b"[..]));
        assert_eq!(card.read("current").unwrap().as_deref(), Some(&b"0"[..]));
        // The game slot was first in the queue; its second write rode along.
        let writes = lock(&card.writes).clone();
        assert_eq!(writes.first().map(String::as_str), Some("game0"));
        assert!(writes.len() <= 3);
    }

    #[test]
    fn a_failed_write_is_reported_kept_and_retried() {
        let card = Card::default();
        card.fail.store(true, Ordering::SeqCst);
        let mut w = behind(&card);
        w.write("game0", b"run");
        assert!(!w.flush());
        assert_eq!(w.flushed(), Some(false));
        // The run is still what the slot reads as, so the next autosave
        // isn't refused as someone else's save.
        assert_eq!(w.read("game0").unwrap().as_deref(), Some(&b"run"[..]));
        card.fail.store(false, Ordering::SeqCst);
        w.write("current", b"0");
        assert!(w.flush());
        assert_eq!(card.read("game0").unwrap().as_deref(), Some(&b"run"[..]));
    }

    #[test]
    fn delete_drops_a_queued_write() {
        let card = Card::default();
        card.hold.store(true, Ordering::SeqCst);
        let mut w = behind(&card);
        w.write("game1", b"x");
        w.write("game2", b"y");
        let release = card.hold.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(50));
            release.store(false, Ordering::SeqCst);
        });
        // Drops game2's queued write, then waits for game1 to finish.
        w.delete("game2");
        t.join().unwrap();
        assert!(w.flush());
        assert_eq!(card.read("game1").unwrap().as_deref(), Some(&b"x"[..]));
        assert_eq!(card.read("game2").unwrap(), None);
        assert_eq!(w.read("game2").unwrap(), None);
    }

    #[test]
    fn dropping_writes_everything_queued() {
        let card = Card::default();
        {
            let mut w = behind(&card);
            w.write("unlocks", b"u");
        }
        assert_eq!(card.read("unlocks").unwrap().as_deref(), Some(&b"u"[..]));
    }

    #[test]
    fn without_a_thread_it_writes_directly() {
        let card = Card::default();
        let mut w = WriteBehind::new(Box::new(card.clone()), |_| None);
        assert!(w.write("game0", b"z"));
        assert_eq!(w.flushed(), Some(true));
        assert_eq!(card.read("game0").unwrap().as_deref(), Some(&b"z"[..]));
    }
}
