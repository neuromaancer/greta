//! Several voices behind the interface of one. Who will need a sentence later says so, and finds it made by then.
//!
//! The sentences are still fetched one by one and in their order. So what is planned with them does not depend on how
//! many voices there are, nor on which one is faster.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;

use crate::worker::{Synthesis, Synthesizer};

/// One that speaks on a thread of the pool.
pub type Voice = Box<dyn Synthesizer + Send>;

/// The voices, for whoever has one of these. They end with the last one.
#[derive(Clone)]
pub struct Pool(Arc<Owner>);

/// Sends the voices home when it is dropped.
struct Owner(Arc<Shared>);

#[derive(Default)]
struct Shared {
    sentences: Mutex<Sentences>,
    /// Something of them has changed.
    changed: Condvar,
}

#[derive(Default)]
struct Sentences {
    /// The most urgent one first.
    wanted: Vec<Sentence>,
    over: bool,
}

struct Sentence {
    ssml: String,
    voice: String,
    state: State,
}

enum State {
    Waits,
    IsMade,
    Done(Result<Synthesis, String>),
}

impl Pool {
    /// Each of `voices` gets a thread. An error if there is none for it.
    pub fn of(voices: Vec<Voice>) -> Result<Pool, String> {
        let shared = Arc::new(Shared::default());
        let pool = Pool(Arc::new(Owner(shared.clone())));
        for voice in voices {
            let shared = shared.clone();
            let thread = thread::Builder::new().name("voice".into());
            let started = thread.spawn(move || shared.speak(voice));
            started.map_err(|e| format!("no thread for a voice: {e}"))?;
        }
        Ok(pool)
    }

    /// Which sentences are wanted from now on, as SSML of Java, the most urgent one first. Those that are new are made as
    /// soon as a voice is free. Those that are not named any more are forgotten: a voice that is making one of them goes
    /// on, but nobody waits for it.
    pub fn want<'a>(&self, sentences: impl Iterator<Item = &'a str>, voice: &str) {
        let shared = &self.0.0;
        let mut now = shared.lock();
        let mut before = std::mem::take(&mut now.wanted);
        for ssml in sentences {
            if now.find(ssml, voice).is_some() {
                continue;
            }
            let known = before.iter().position(|sentence| sentence.is(ssml, voice));
            now.wanted.push(match known {
                Some(at) => before.remove(at),
                None => Sentence::new(ssml, voice),
            });
        }
        shared.changed.notify_all();
    }
}

impl Synthesizer for Pool {
    /// The voice that speaks it makes its own request of it.
    fn request(&self, ssml: &str, _voice: &str) -> String {
        ssml.to_string()
    }

    /// Waits until the sentence is made. If nobody [wanted](Pool::want) it, it is made now, before the others. An error if
    /// it is forgotten meanwhile. One that could not be made is tried again when it is wanted again, as with one voice.
    fn synthesize(&mut self, ssml: &str, voice: &str) -> Result<Synthesis, String> {
        let shared = &self.0.0;
        let mut now = shared.lock();
        let unknown = now.find(ssml, voice).is_none();
        if unknown {
            now.wanted.insert(0, Sentence::new(ssml, voice));
            shared.changed.notify_all();
        }
        loop {
            if now.over {
                return Err("the voices have stopped".into());
            }
            let at = now.find(ssml, voice);
            let at = at.ok_or("the sentence is not wanted any more")?;
            if let State::Done(said) = &now.wanted[at].state {
                let said = said.clone();
                if unknown || said.is_err() {
                    now.wanted.remove(at);
                }
                return said;
            }
            now = shared.changed.wait(now).unwrap();
        }
    }

    fn pool(&self) -> Option<Pool> {
        Some(self.clone())
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        self.0.lock().over = true;
        self.0.changed.notify_all();
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Sentences> {
        self.sentences.lock().unwrap()
    }

    /// The work of one voice.
    fn speak(&self, mut tts: Voice) {
        while let Some((ssml, voice)) = self.next() {
            // A panic must not leave somebody waiting, nor silence the other voices.
            let said = catch_unwind(AssertUnwindSafe(|| {
                let request = tts.request(&ssml, &voice);
                tts.synthesize(&request, &voice)
            }));
            let said = said.unwrap_or_else(|_| Err("the voice failed".into()));
            let mut now = self.lock();
            if let Some(at) = now.find(&ssml, &voice) {
                now.wanted[at].state = State::Done(said);
                self.changed.notify_all();
            }
        }
    }

    /// The most urgent sentence that nobody makes yet, once there is one; `None` when it is over.
    fn next(&self) -> Option<(String, String)> {
        let mut now = self.lock();
        loop {
            if now.over {
                return None;
            }
            let mut wanted = now.wanted.iter_mut();
            if let Some(next) = wanted.find(|it| matches!(it.state, State::Waits)) {
                next.state = State::IsMade;
                return Some((next.ssml.clone(), next.voice.clone()));
            }
            now = self.changed.wait(now).unwrap();
        }
    }
}

impl Sentences {
    fn find(&self, ssml: &str, voice: &str) -> Option<usize> {
        self.wanted
            .iter()
            .position(|sentence| sentence.is(ssml, voice))
    }
}

impl Sentence {
    fn new(ssml: &str, voice: &str) -> Sentence {
        Sentence {
            ssml: ssml.to_string(),
            voice: voice.to_string(),
            state: State::Waits,
        }
    }

    fn is(&self, ssml: &str, voice: &str) -> bool {
        self.ssml == ssml && self.voice == voice
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
    use std::time::Duration;

    use super::*;

    const PATIENCE: Duration = Duration::from_secs(20);

    /// Says which sentence it begins, and makes it once it is told to.
    struct Slow {
        begins: Sender<String>,
        goes_on: Receiver<()>,
    }

    impl Synthesizer for Slow {
        fn request(&self, ssml: &str, voice: &str) -> String {
            format!("{ssml} by {voice}")
        }

        fn synthesize(&mut self, ssml: &str, _voice: &str) -> Result<Synthesis, String> {
            self.begins.send(ssml.to_string()).unwrap();
            self.goes_on.recv_timeout(PATIENCE).unwrap();
            match ssml.split(' ').next() {
                Some("bad") => Err(format!("cannot say {ssml}")),
                Some("worse") => panic!("cannot say {ssml}"),
                _ => Ok(made(ssml)),
            }
        }
    }

    fn made(ssml: &str) -> Synthesis {
        Synthesis {
            wav: ssml.into(),
            events: Vec::new(),
        }
    }

    /// A pool of `voices`, what they begin, and what makes each of them go on.
    fn pool(voices: usize) -> (Pool, Receiver<String>, Vec<Sender<()>>) {
        let (begins, begun) = channel();
        let (go_on, voices): (Vec<_>, Vec<Voice>) = (0..voices)
            .map(|_| {
                let (go_on, goes_on) = channel();
                let begins = begins.clone();
                (go_on, Box::new(Slow { begins, goes_on }) as Voice)
            })
            .unzip();
        (Pool::of(voices).unwrap(), begun, go_on)
    }

    fn next(begun: &Receiver<String>) -> String {
        begun.recv_timeout(PATIENCE).unwrap()
    }

    #[test]
    fn the_sentences_are_made_at_once_and_fetched_in_order() {
        let (mut pool, begun, go_on) = pool(3);
        pool.want(["a", "bad", "c", "d"].into_iter(), "V");
        let mut first = [next(&begun), next(&begun), next(&begun)];
        first.sort();
        assert_eq!(first, ["a by V", "bad by V", "c by V"]);
        assert!(begun.try_recv().is_err(), "there are three voices");
        for voice in &go_on {
            voice.send(()).unwrap();
        }
        assert_eq!(next(&begun), "d by V");
        assert_eq!(pool.synthesize("a", "V"), Ok(made("a by V")));
        let error = pool.synthesize("bad", "V").unwrap_err();
        assert_eq!(error, "cannot say bad by V");
        assert_eq!(pool.synthesize("c", "V"), Ok(made("c by V")));
        // Whoever has it goes on.
        for voice in &go_on {
            voice.send(()).unwrap();
        }
        assert_eq!(pool.synthesize("d", "V"), Ok(made("d by V")));
    }

    #[test]
    fn a_sentence_that_nobody_announced_is_made_before_the_others() {
        let (pool, begun, go_on) = pool(1);
        pool.want(["a", "b"].into_iter(), "V");
        assert_eq!(next(&begun), "a by V");
        let mut other = pool.clone();
        let fetch = thread::spawn(move || other.synthesize("urgent", "V"));
        while pool.0.0.lock().find("urgent", "V").is_none() {
            thread::yield_now();
        }
        go_on[0].send(()).unwrap();
        assert_eq!(next(&begun), "urgent by V");
        go_on[0].send(()).unwrap();
        assert_eq!(fetch.join().unwrap(), Ok(made("urgent by V")));
        assert_eq!(next(&begun), "b by V");
        go_on[0].send(()).unwrap();
        assert!(pool.0.0.lock().find("urgent", "V").is_none());
    }

    #[test]
    fn nobody_waits_for_a_sentence_that_is_not_wanted_any_more() {
        let (pool, begun, go_on) = pool(1);
        pool.want(["a", "b", "c"].into_iter(), "V");
        assert_eq!(next(&begun), "a by V");
        let mut other = pool.clone();
        let fetch = thread::spawn(move || other.synthesize("a", "V"));
        // More than once, since it may only begin to wait after the first time.
        while !fetch.is_finished() {
            pool.want(["c"].into_iter(), "V");
            thread::yield_now();
        }
        assert!(fetch.join().unwrap().is_err());
        // The voice had it already, and makes it to the end; `b` was not begun, and is not.
        go_on[0].send(()).unwrap();
        assert_eq!(next(&begun), "c by V");
        go_on[0].send(()).unwrap();
        assert_eq!(pool.clone().synthesize("c", "V"), Ok(made("c by V")));
    }

    #[test]
    fn a_sentence_that_is_still_wanted_is_not_made_twice() {
        let (mut pool, begun, go_on) = pool(2);
        pool.want(["a"].into_iter(), "V");
        assert_eq!(next(&begun), "a by V");
        pool.want(["a", "a"].into_iter(), "V");
        for voice in &go_on {
            voice.send(()).unwrap();
        }
        assert_eq!(pool.synthesize("a", "V"), Ok(made("a by V")));
        pool.want(["a"].into_iter(), "V");
        assert_eq!(pool.synthesize("a", "V"), Ok(made("a by V")));
        assert!(begun.try_recv().is_err());
    }

    #[test]
    fn a_sentence_that_failed_is_tried_again() {
        let (mut pool, begun, go_on) = pool(1);
        for _ in 0..2 {
            pool.want(["bad"].into_iter(), "V");
            assert_eq!(next(&begun), "bad by V");
            go_on[0].send(()).unwrap();
            assert!(pool.synthesize("bad", "V").is_err());
        }
    }

    #[test]
    fn a_voice_that_panics_goes_on_with_the_next_sentence() {
        let (mut pool, begun, go_on) = pool(1);
        pool.want(["worse", "a"].into_iter(), "V");
        go_on[0].send(()).unwrap();
        assert!(pool.synthesize("worse", "V").is_err());
        go_on[0].send(()).unwrap();
        assert_eq!(pool.synthesize("a", "V"), Ok(made("a by V")));
        drop(begun);
    }

    #[test]
    fn the_voices_end_with_the_last_one_who_has_the_pool() {
        let (pool, begun, _go_on) = pool(2);
        drop(pool);
        // Each has let go of what it told with.
        assert!(
            begun
                .recv_timeout(PATIENCE)
                .is_err_and(|e| e == RecvTimeoutError::Disconnected)
        );
    }
}
