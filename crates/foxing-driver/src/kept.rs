//! S4: readers do not wait on writers.
//!
//! A public read (the map, the board, the Conclave's book, the economy, the cloak,
//! the schema, an anonymous page of the log) was a walk of the world under the
//! world's lock. Each watcher stood in the line with every player's command, and
//! held the line while its answer was made; a hundred pages open on the board were
//! a hundred walks.
//!
//! Here each such answer is kept as it was last made, already written out, beside
//! the count of the world's writes it was made at. A reader is handed the kept
//! answer without touching the world when nothing has been written since, and it is
//! handed the same bytes as every other reader. When something has been written,
//! one reader makes the answer again and the rest take what is kept; and if a writer
//! has the world at that moment, that one reader takes the kept answer too, and the
//! answer is made again behind it. So with an answer kept, no read waits for the
//! world's lock, and however many are watching the world is walked once a change at
//! most, and no oftener than the answer's `least`.
//!
//! What this does not cover: a read as someone (`/v0/observe`, a page of the log
//! with a name, `/v0/view`), which checks a passphrase and spends that name's
//! budget, and so takes the world as it always did; and the first asking of
//! anything, which has nothing kept and makes it.

use crate::world::World;
use axum::body::Bytes;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock, TryLockError};
use std::time::{Duration, Instant};

/// How long a kept answer stands.
#[derive(Clone, Copy)]
pub struct Stands {
    /// Younger than this, it is served whatever has been written since: what bounds
    /// how often the world is walked for it, and how stale a reader may see it.
    pub least: Duration,
    /// Older than this, it is made again though nothing was written: the world
    /// fades by the clock, and an answer may say what time it is.
    pub most: Duration,
}

impl Stands {
    pub const fn secs(least: u64, most: u64) -> Stands {
        Stands {
            least: Duration::from_secs(least),
            most: Duration::from_secs(most),
        }
    }
}

/// One answer, written out.
pub struct Answer {
    pub body: Bytes,
    /// The world's count of writes when it was made.
    writes: u64,
    at: Instant,
}

#[derive(Default)]
struct Slot {
    cur: RwLock<Option<Arc<Answer>>>,
    /// Someone is making this answer again.
    making: AtomicBool,
    /// Held by the first maker, so those who come before anything is kept wait for
    /// that one and not for the world each.
    first: Mutex<()>,
}

/// Lets go of `making` however the making ends.
struct Making(Arc<Slot>);
impl Drop for Making {
    fn drop(&mut self) {
        self.0.making.store(false, Ordering::SeqCst);
    }
}

/// Why no answer.
pub enum Refused<E> {
    /// The world's lock is poisoned.
    Poisoned,
    /// The answer could not be made.
    Make(E),
}

/// The most answers kept at once. The named ones are a dozen and always kept; the
/// rest are the cloak's queries and pages of the log, which anyone may ask in any
/// number, and whose keys begin with [`ASKED`]: the one made longest ago gives its
/// place to a new one.
const MOST_KEPT: usize = 256;
/// What begins the key of an answer to a question of the asker's own wording.
pub const ASKED: char = '?';
/// A key longer than this is not kept: the answer is made for its asker alone.
pub const LONGEST_KEY: usize = 2048;
/// An asked answer larger than this is not kept either (a thousand events of the
/// log, say): with every place taken by the largest that is kept, the kept answers
/// are some thirty megabytes and no more.
const LARGEST_ASKED: usize = 128 * 1024;

/// The kept answers of one world.
pub struct Kept {
    /// The world's own count of the events it has written, which it raises under
    /// its lock and anyone may read without it.
    writes: Arc<AtomicU64>,
    slots: Mutex<HashMap<String, Arc<Slot>>>,
    /// Served from what was kept, the world untouched.
    served: AtomicU64,
    /// Of those, served a write or more behind because the answer was being made
    /// again, or a writer had the world.
    behind: AtomicU64,
    /// Made: the world walked.
    made: AtomicU64,
    /// Of those, made behind a reader who had already been answered.
    made_behind: AtomicU64,
}

impl Kept {
    pub fn new(writes: Arc<AtomicU64>) -> Kept {
        Kept {
            writes,
            slots: Mutex::new(HashMap::new()),
            served: AtomicU64::new(0),
            behind: AtomicU64::new(0),
            made: AtomicU64::new(0),
            made_behind: AtomicU64::new(0),
        }
    }

    /// For the operator (`GET /v0/ops`).
    pub fn report(&self) -> Value {
        json!({
            "served_kept": self.served.load(Ordering::Relaxed),
            "of_those_behind": self.behind.load(Ordering::Relaxed),
            "made": self.made.load(Ordering::Relaxed),
            "of_those_behind_a_reader": self.made_behind.load(Ordering::Relaxed),
            "kept": self.slots.lock().map(|m| m.len()).unwrap_or(0),
        })
    }

    fn slot(&self, key: &str) -> Arc<Slot> {
        let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = slots.get(key) {
            return Arc::clone(s);
        }
        if key.starts_with(ASKED) && slots.len() >= MOST_KEPT {
            // Room for one more: the asked answer made longest ago goes, and one
            // never made before any that was.
            let oldest = slots
                .iter()
                .filter(|(k, _)| k.starts_with(ASKED))
                .map(|(k, s)| {
                    let at = s.cur.read().ok().and_then(|g| g.as_ref().map(|a| a.at));
                    (at, k.clone())
                })
                .min_by_key(|(at, _)| *at)
                .map(|(_, k)| k);
            if let Some(k) = oldest {
                slots.remove(&k);
            }
        }
        let s = Arc::new(Slot::default());
        slots.insert(key.to_string(), Arc::clone(&s));
        s
    }

    /// The answer under `key`: kept if it stands, made by `make` if not.
    pub fn answer<E, F>(
        &self,
        key: &str,
        stands: Stands,
        world: &Arc<Mutex<World>>,
        make: F,
    ) -> Result<Arc<Answer>, Refused<E>>
    where
        F: FnOnce(&World) -> Result<Value, E> + Send + 'static,
        E: Send + 'static,
    {
        let slot = self.slot(key);
        let largest = if key.starts_with(ASKED) {
            LARGEST_ASKED
        } else {
            usize::MAX
        };
        let writes = self.writes.load(Ordering::SeqCst);
        let cur = slot.cur.read().ok().and_then(|g| g.clone());
        if let Some(kept) = cur {
            let age = kept.at.elapsed();
            if age < stands.least || (kept.writes == writes && age < stands.most) {
                self.served.fetch_add(1, Ordering::Relaxed);
                return Ok(kept);
            }
            // It no longer stands. One maker at a time; every other reader takes
            // what is kept.
            if slot.making.swap(true, Ordering::SeqCst) {
                self.served.fetch_add(1, Ordering::Relaxed);
                self.behind.fetch_add(1, Ordering::Relaxed);
                return Ok(kept);
            }
            let making = Making(Arc::clone(&slot));
            return match world.try_lock() {
                Ok(w) => {
                    let made =
                        make_it(&slot, &self.writes, w, make, largest).map_err(Refused::Make);
                    drop(making);
                    self.made.fetch_add(1, Ordering::Relaxed);
                    made
                }
                Err(TryLockError::WouldBlock) => {
                    // A writer has the world. This reader does not wait for it: it
                    // takes the kept answer, and the answer is made again behind it.
                    let world = Arc::clone(world);
                    let counter = Arc::clone(&self.writes);
                    std::thread::spawn(move || {
                        let _making = making;
                        if let Ok(w) = world.lock() {
                            let _ = make_it(&slot, &counter, w, make, largest);
                        }
                    });
                    self.served.fetch_add(1, Ordering::Relaxed);
                    self.behind.fetch_add(1, Ordering::Relaxed);
                    self.made.fetch_add(1, Ordering::Relaxed);
                    self.made_behind.fetch_add(1, Ordering::Relaxed);
                    Ok(kept)
                }
                Err(TryLockError::Poisoned(_)) => Err(Refused::Poisoned),
            };
        }
        // Nothing kept: the first reader makes it, and waits for the world to.
        let _first = slot.first.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(kept) = slot.cur.read().ok().and_then(|g| g.clone()) {
            self.served.fetch_add(1, Ordering::Relaxed);
            return Ok(kept);
        }
        let w = world.lock().map_err(|_| Refused::Poisoned)?;
        self.made.fetch_add(1, Ordering::Relaxed);
        make_it(&slot, &self.writes, w, make, largest).map_err(Refused::Make)
    }

    /// The answer made for its asker and not kept: a key too long to keep.
    pub fn unkept<E>(
        world: &Arc<Mutex<World>>,
        make: impl FnOnce(&World) -> Result<Value, E>,
    ) -> Result<Arc<Answer>, Refused<E>> {
        let w = world.lock().map_err(|_| Refused::Poisoned)?;
        let v = make(&w).map_err(Refused::Make)?;
        drop(w);
        Ok(Arc::new(Answer {
            body: Bytes::from(serde_json::to_vec(&v).unwrap_or_default()),
            writes: 0,
            at: Instant::now(),
        }))
    }
}

/// Walk the world for the answer, let the world go, then write the answer out and
/// keep it: the writing-out is the reader's time and not the world's.
fn make_it<E>(
    slot: &Slot,
    counter: &AtomicU64,
    w: std::sync::MutexGuard<'_, World>,
    make: impl FnOnce(&World) -> Result<Value, E>,
    largest: usize,
) -> Result<Arc<Answer>, E> {
    // Read with the world held: nothing is written while it is.
    let writes = counter.load(Ordering::SeqCst);
    let at = Instant::now();
    let v = make(&w)?;
    drop(w);
    let answer = Arc::new(Answer {
        body: Bytes::from(serde_json::to_vec(&v).unwrap_or_default()),
        writes,
        at,
    });
    if let Ok(mut cur) = slot.cur.write() {
        *cur = (answer.body.len() <= largest).then(|| Arc::clone(&answer));
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disremembered;

    const NOW: Stands = Stands {
        least: Duration::ZERO,
        most: Duration::from_secs(3600),
    };

    fn rooms(w: &World) -> Result<Value, String> {
        Ok(json!({"entities": w.store.entities().count()}))
    }

    fn body(a: &Answer) -> Value {
        serde_json::from_slice(&a.body).unwrap()
    }

    /// Something written: a name arrives.
    fn write(s: &crate::net::Shared, name: &str) {
        let mut w = s.world.lock().unwrap();
        disremembered::login(&mut w, name, "test", "correct-horse-battery").unwrap();
    }

    #[test]
    fn a_quiet_world_is_walked_once_however_many_read() {
        let s = crate::mcp::tests::shared();
        let a = s.kept.answer("t", NOW, &s.world, rooms).ok().unwrap();
        for _ in 0..100 {
            let b = s.kept.answer("t", NOW, &s.world, rooms).ok().unwrap();
            assert!(Arc::ptr_eq(&a, &b), "the same bytes, not a copy");
        }
        let r = s.kept.report();
        assert_eq!(r["made"], 1, "{r}");
        assert_eq!(r["served_kept"], 100, "{r}");
    }

    #[test]
    fn a_write_makes_the_answer_again_and_no_sooner_than_its_least() {
        let s = crate::mcp::tests::shared();
        let slow = Stands::secs(3600, 3600);
        let a = s.kept.answer("slow", slow, &s.world, rooms).ok().unwrap();
        let b = s.kept.answer("now", NOW, &s.world, rooms).ok().unwrap();
        write(&s, "kept-one");
        // Inside its least, the kept answer stands though the world has moved.
        let a2 = s.kept.answer("slow", slow, &s.world, rooms).ok().unwrap();
        assert!(Arc::ptr_eq(&a, &a2));
        // With no least, the next reader has the world as it is.
        let b2 = s.kept.answer("now", NOW, &s.world, rooms).ok().unwrap();
        assert!(!Arc::ptr_eq(&b, &b2));
        assert!(
            body(&b2)["entities"].as_u64() > body(&b)["entities"].as_u64(),
            "{} then {}",
            body(&b),
            body(&b2)
        );
        // And past its most, an answer is made again though nothing was written.
        let brief = Stands {
            least: Duration::ZERO,
            most: Duration::ZERO,
        };
        let b3 = s.kept.answer("now", brief, &s.world, rooms).ok().unwrap();
        assert!(!Arc::ptr_eq(&b2, &b3));
    }

    /// S4 itself: with the world held by a writer, a reader is answered at once
    /// from what is kept, and has the new answer once the writer lets go.
    #[test]
    fn a_reader_does_not_wait_on_a_writer() {
        let s = crate::mcp::tests::shared();
        let a = s.kept.answer("t", NOW, &s.world, rooms).ok().unwrap();
        write(&s, "kept-two");
        let held = s.world.lock().unwrap();
        let asked = Instant::now();
        // A hundred readers while the writer has the world: none waits, and the
        // world is asked for once.
        for _ in 0..100 {
            let b = s.kept.answer("t", NOW, &s.world, rooms).ok().unwrap();
            assert!(Arc::ptr_eq(&a, &b));
        }
        assert!(
            asked.elapsed() < Duration::from_secs(2),
            "{:?}",
            asked.elapsed()
        );
        let r = s.kept.report();
        assert_eq!(r["made"], 2, "the first, and one behind the readers: {r}");
        assert_eq!(r["of_those_behind_a_reader"], 1, "{r}");
        assert_eq!(r["of_those_behind"], 100, "{r}");
        drop(held);
        // The answer made behind them is there soon after the writer lets go.
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let b = s.kept.answer("t", NOW, &s.world, rooms).ok().unwrap();
            if !Arc::ptr_eq(&a, &b) {
                assert!(body(&b)["entities"].as_u64() > body(&a)["entities"].as_u64());
                break;
            }
            assert!(Instant::now() < until, "never made again");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(s.kept.report()["made"], 2);
    }

    #[test]
    fn an_answer_that_cannot_be_made_is_not_kept() {
        let s = crate::mcp::tests::shared();
        let no = |_: &World| -> Result<Value, String> { Err("no".into()) };
        assert!(matches!(
            s.kept.answer("t", NOW, &s.world, no),
            Err(Refused::Make(_))
        ));
        let a = s.kept.answer("t", NOW, &s.world, rooms).ok().unwrap();
        assert!(body(&a)["entities"].as_u64() > Some(0));
    }

    #[test]
    fn an_asked_answer_too_large_is_made_and_not_kept() {
        let s = crate::mcp::tests::shared();
        let large = |_: &World| -> Result<Value, String> { Ok(json!("x".repeat(LARGEST_ASKED))) };
        let a = s.kept.answer("?large", NOW, &s.world, large).ok().unwrap();
        let b = s.kept.answer("?large", NOW, &s.world, large).ok().unwrap();
        assert!(!Arc::ptr_eq(&a, &b) && a.body == b.body);
        // A named answer is kept whatever its size: the board is what it is.
        let a = s.kept.answer("large", NOW, &s.world, large).ok().unwrap();
        let b = s.kept.answer("large", NOW, &s.world, large).ok().unwrap();
        assert!(Arc::ptr_eq(&a, &b));
    }

    #[test]
    fn no_more_are_kept_than_there_is_room_for() {
        let s = crate::mcp::tests::shared();
        let map = s.kept.answer("map", NOW, &s.world, rooms).ok().unwrap();
        for i in 0..MOST_KEPT + 40 {
            s.kept
                .answer(&format!("?k{i}"), NOW, &s.world, rooms)
                .ok()
                .unwrap();
        }
        assert_eq!(s.kept.report()["kept"], MOST_KEPT as u64);
        // A named answer is not what makes room.
        let again = s.kept.answer("map", NOW, &s.world, rooms).ok().unwrap();
        assert!(Arc::ptr_eq(&map, &again));
    }
}
