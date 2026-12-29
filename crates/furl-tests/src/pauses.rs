//! Somebody who presses the button for a pause again and again.
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use furl_engine::StopToken;

/// Lets a paused job end when the test that waits for it goes wrong, or it would wait for ever.
pub struct LetGo<'a>(pub &'a StopToken);
impl Drop for LetGo<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.stop();
        }
    }
}

/// Runs something that is paused every few milliseconds, each time somewhere else. Also says how often that was.
pub fn with_pauses<R>(run: impl FnOnce(&StopToken) -> R) -> (R, u32) {
    /// Also if it panics.
    struct Over<'a>(&'a AtomicBool);
    impl Drop for Over<'_> {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Release);
        }
    }
    let (stop, done) = (StopToken::new(), AtomicBool::new(false));
    std::thread::scope(|scope| {
        let somebody = scope.spawn(|| {
            let mut n = 0;
            while !done.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(1 + n * 7 % 23));
                stop.pause();
                std::thread::sleep(Duration::from_millis(1 + n * 5 % 13));
                stop.resume();
                n += 1;
            }
            n as u32
        });
        let over = Over(&done);
        let r = run(&stop);
        drop(over);
        (r, somebody.join().unwrap())
    })
}
