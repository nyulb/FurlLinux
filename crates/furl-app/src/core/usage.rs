//! What a job takes of the PC: for the meters while it runs, and for what is said in the end.
use crate::ui::host::Load;

/// Seconds between two numbers for the processors. More often they would only flicker.
const PACE: f64 = 0.25;
/// Until there is a first one. What is over sooner says nothing about them.
const FIRST: f64 = 0.1;

#[derive(Clone, Copy, Debug, Default)]
pub struct Usage {
    /// When somebody has looked the last time, and what there was.
    seen: Option<(f64, Load)>,
    /// Seconds, and how much of them all processors together have worked, since the last number.
    span: (f64, f64),
    /// How many seconds all processors together have worked in the whole job, without its pauses.
    worked: f64,
    /// The share of all processors, from 0 to 1.
    pub processors: Option<f64>,
    most_processors: f64,
    /// Bytes.
    pub memory: u64,
    pub most_memory: u64,
}
impl Usage {
    /// `now`: seconds of the clock of the window. Returns whether there are new numbers to show.
    pub fn look(&mut self, now: f64, load: Load, paused: bool) -> bool {
        self.memory = load.memory;
        self.most_memory = self.most_memory.max(load.memory);
        let Some((then, before)) = self.seen.replace((now, load)) else { return true };
        let time = (now - then).max(0.0);
        let work = (load.worked - before.worked) / f64::from(load.processors.max(1));
        self.span = (self.span.0 + time, self.span.1 + work);
        self.worked += if paused { 0.0 } else { work };
        if self.span.0 < if self.processors.is_some() { PACE } else { FIRST } {
            return false;
        }
        let (time, work) = std::mem::take(&mut self.span);
        let share = (work / time).clamp(0.0, 1.0);
        self.processors = Some(share);
        self.most_processors = self.most_processors.max(share);
        true
    }
    /// The share of all processors in a job that took so many seconds without its pauses, and the most of it. None if it
    /// was over too soon to tell.
    pub fn in_all(&self, seconds: f64) -> Option<(f64, f64)> {
        self.processors.filter(|_| seconds >= FIRST)?;
        let average = (self.worked / seconds).clamp(0.0, 1.0);
        Some((average, self.most_processors.max(average)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        let load = |worked: f64, memory: u64| Load { worked, processors: 4, memory, memory_total: 1000 };
        let mut u = Usage::default();
        assert!(u.look(10.0, load(100.0, 50), false) && u.processors.is_none() && u.in_all(1.0).is_none());
        // two of four processors, looked at sixty times a second
        let mut told = 0;
        for i in 1..=60u32 {
            let t = f64::from(i) / 60.0;
            told += u32::from(u.look(10.0 + t, load(100.0 + 2.0 * t, 50 + u64::from(i)), false));
        }
        assert!((3..=5).contains(&told), "{told} numbers in a second");
        assert!((u.processors.unwrap() - 0.5).abs() < 0.01 && u.memory == 110);
        // A pause: the first number still has some of the work in it, then the meter is at 0. What is said in the end is about
        // the work, even if something goes on meanwhile.
        assert!(u.look(12.0, load(102.0, 60), true) && u.processors.unwrap() < 0.12 && u.memory == 60);
        assert!(u.look(12.3, load(102.0, 60), true) && u.processors == Some(0.0));
        u.look(100.0, load(110.0, 60), true);
        let (average, most) = u.in_all(1.0).unwrap();
        assert!((average - 0.5).abs() < 0.01 && (most - 0.5).abs() < 0.01 && u.most_memory == 110);
        // all of them, and a bit more than that because clocks are not exact
        u.look(100.5, load(112.2, 60), false);
        assert_eq!((u.processors, u.in_all(1.5).unwrap().1), (Some(1.0), 1.0));
        assert!((u.in_all(1.5).unwrap().0 - 0.7).abs() < 0.01);
        // over before anybody could tell, except how much memory it was
        let mut short = Usage::default();
        short.look(1.0, load(0.0, 7), false);
        short.look(1.05, load(0.1, 9), false);
        assert!(short.in_all(0.05).is_none() && short.most_memory == 9);
    }
}
