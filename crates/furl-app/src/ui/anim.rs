//! Time-based values. There is no list of running animations: whoever paints a moving value asks the canvas for another
//! frame, so when nothing moves nothing is scheduled.
use std::cell::Cell;

thread_local!(static ENABLED: Cell<bool> = const { Cell::new(true) });
/// The "animation effects" setting of Windows.
pub fn motion_enabled() -> bool {
    ENABLED.get()
}
pub fn enable_motion(on: bool) {
    ENABLED.set(on);
}

// seconds
pub const HOVER: f64 = 0.09;
pub const MENU: f64 = 0.12;
pub const VIEW: f64 = 0.22;
/// How far things rise into place, in DIPs.
pub const RISE: f32 = 12.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Ease {
    #[default]
    Out,
    InOut,
    Linear,
}
pub fn ease(kind: Ease, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let left = 1.0 - t;
    match kind {
        Ease::Linear => t,
        Ease::InOut if t < 0.5 => 4.0 * t * t * t,
        Ease::InOut => 1.0 - 4.0 * left * left * left,
        Ease::Out => 1.0 - left * left * left,
    }
}

/// A number that moves to a target over a fixed time.
#[derive(Clone, Copy, Debug, Default)]
pub struct Fade {
    from: f32,
    to: f32,
    start: f64,
    seconds: f64,
    kind: Ease,
}
impl Fade {
    pub const fn new(v: f32) -> Self {
        Self { from: v, to: v, start: 0.0, seconds: 0.0, kind: Ease::Out }
    }
    pub fn at(&self, now: f64) -> f32 {
        if self.seconds <= 0.0 {
            return self.to;
        }
        self.from + (self.to - self.from) * ease(self.kind, ((now - self.start) / self.seconds) as f32)
    }
    pub fn target(&self) -> f32 {
        self.to
    }
    pub fn moving(&self, now: f64) -> bool {
        self.seconds > 0.0 && now < self.start + self.seconds
    }
}
/// Fades live in cells: whoever paints or handles input only has a shared reference to its widget.
pub trait Moves {
    fn go(&self, target: f32, now: f64, seconds: f64) {
        self.go_with(target, now, seconds, Ease::Out);
    }
    fn go_with(&self, target: f32, now: f64, seconds: f64, kind: Ease);
    fn snap(&self, v: f32);
    fn at(&self, now: f64) -> f32;
    fn target(&self) -> f32;
    fn moving(&self, now: f64) -> bool;
}
impl Moves for Cell<Fade> {
    fn go_with(&self, target: f32, now: f64, seconds: f64, kind: Ease) {
        let f = self.get();
        if target == f.to && (!f.moving(now) || f.seconds == seconds) {
            return;
        }
        let seconds = if motion_enabled() { seconds } else { 0.0 };
        self.set(Fade { from: f.at(now), to: target, start: now, seconds, kind });
    }
    fn snap(&self, v: f32) {
        self.set(Fade::new(v));
    }
    fn at(&self, now: f64) -> f32 {
        self.get().at(now)
    }
    fn target(&self) -> f32 {
        self.get().target()
    }
    fn moving(&self, now: f64) -> bool {
        self.get().moving(now)
    }
}

/// A number that chases its target and never overshoots; the target may move all the time (scrolling, progress).
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    value: f64,
    target: f64,
    time: f64,
    rate: f64,
}
impl Default for Glide {
    fn default() -> Self {
        Self::new(18.0)
    }
}
impl Glide {
    pub const fn new(rate: f64) -> Self {
        Self { value: 0.0, target: 0.0, time: 0.0, rate }
    }
    pub fn to(&mut self, target: f64) {
        self.target = target;
    }
    pub fn snap(&mut self, v: f64) {
        self.value = v;
        self.target = v;
        self.time = 0.0;
    }
    pub fn value(&self) -> f64 {
        self.value
    }
    pub fn target(&self) -> f64 {
        self.target
    }
    /// Moves to `now`; returns true while still under way.
    pub fn step(&mut self, now: f64, close_enough: f64) -> bool {
        let dt = if self.time > 0.0 { (now - self.time).clamp(0.0, 0.05) } else { 1.0 / 60.0 };
        self.time = now;
        if !motion_enabled() {
            self.value = self.target;
        }
        self.value += (self.target - self.value) * (1.0 - (-dt * self.rate).exp());
        if (self.target - self.value).abs() > close_enough {
            return true;
        }
        self.value = self.target;
        self.time = 0.0;
        false
    }
}

/// A number on a spring: it keeps its speed when the target moves, so what comes in steps (the progress of a job) goes on
/// evenly. The way it takes is the same at every refresh rate.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    value: f64,
    /// Per second.
    speed: f64,
    target: f64,
    time: f64,
}
impl Spring {
    pub fn to(&mut self, target: f64) {
        self.target = target;
    }
    pub fn snap(&mut self, v: f64) {
        *self = Self { value: v, target: v, ..Self::default() };
    }
    pub fn push(&mut self, speed: f64) {
        self.speed += speed;
    }
    pub fn value(&self) -> f64 {
        self.value
    }
    pub fn speed(&self) -> f64 {
        self.speed
    }
    pub fn target(&self) -> f64 {
        self.target
    }
    /// Moves to `now`; returns true while still under way. `rate` says how hard it pulls. With a `damping` of 1 it never swings
    /// past a target that stays where it is, below that it does, and comes back.
    pub fn step(&mut self, now: f64, rate: f64, damping: f64, close_enough: f64) -> bool {
        let dt = if self.time > 0.0 { (now - self.time).clamp(0.0, 0.1) } else { 1.0 / 60.0 };
        self.time = now;
        if !motion_enabled() {
            self.snap(self.target);
            return false;
        }
        // The exact solution, not steps of an approximation: x'' = -rate^2 x - 2 damping rate x'
        let (x, v, fall) = (self.value - self.target, self.speed, (-damping * rate * dt).exp());
        let (x, v) = if damping >= 1.0 {
            let b = v + rate * x;
            ((x + b * dt) * fall, (v - rate * b * dt) * fall)
        } else {
            let turn = rate * (1.0 - damping * damping).sqrt();
            let b = (v + damping * rate * x) / turn;
            let (sin, cos) = (turn * dt).sin_cos();
            (
                (x * cos + b * sin) * fall,
                ((b * turn - damping * rate * x) * cos - (x * turn + damping * rate * b) * sin) * fall,
            )
        };
        (self.value, self.speed) = (self.target + x, v);
        if x.abs() > close_enough || v.abs() > close_enough * rate {
            return true;
        }
        self.snap(self.target);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn springs() {
        // where it is after a quarter of a second, and how far it has been at most
        let run = |rate: f64, damping: f64| {
            let (mut s, mut most, mut frame) = (Spring::default(), 0f64, 0.0);
            s.to(1.0);
            s.step(1.0, 10.0, damping, 1e-4);
            let mut quarter = 0.0;
            while s.step(1.0 + frame / rate, 10.0, damping, 1e-4) {
                most = most.max(s.value());
                if frame / rate <= 0.25 {
                    quarter = s.value();
                }
                frame += 1.0;
                assert!(frame < 10.0 * rate, "it never comes to rest");
            }
            assert_eq!((s.value(), s.speed()), (1.0, 0.0));
            (quarter, most)
        };
        for damping in [1.0, 0.6] {
            let (slow, fast) = (run(60.0, damping), run(240.0, damping));
            assert!((slow.0 - fast.0).abs() < 1e-9 && (slow.1 - fast.1).abs() < 0.01, "{slow:?} {fast:?}");
            assert!(if damping < 1.0 { fast.1 > 1.05 && fast.1 < 1.15 } else { fast.1 <= 1.0 }, "{fast:?}");
        }
        // Progress that comes in steps: it goes on evenly in between, while a glide starts anew each time.
        let (mut s, mut speeds) = (Spring::default(), Vec::new());
        for frame in 0..180 {
            if frame % 6 == 0 {
                s.to(f64::from(frame) / 180.0);
            }
            s.step(1.0 + f64::from(frame) / 60.0, 9.0, 1.0, 1e-4);
            speeds.push(s.speed());
        }
        let steady = &speeds[90..];
        let (least, most) = steady.iter().fold((f64::MAX, 0f64), |(l, m), &v| (l.min(v), m.max(v)));
        assert!(least > 0.7 * most, "{least} to {most}");
    }

    #[test]
    fn fades() {
        let f = Cell::new(Fade::default());
        f.go(1.0, 10.0, 0.1);
        assert_eq!(f.at(10.0), 0.0);
        assert!(f.at(10.05) > 0.5 && f.at(10.05) < 1.0 && f.moving(10.05));
        assert_eq!((f.at(10.2), f.moving(10.2)), (1.0, false));
        f.go(0.0, 10.05, 0.1); // turns around without a jump
        assert!(f.at(10.05) > 0.5);
        f.snap(0.3);
        assert_eq!((f.at(0.0), f.target()), (0.3, 0.3));
        assert_eq!((ease(Ease::InOut, 0.5), ease(Ease::Linear, 2.0)), (0.5, 1.0));
    }

    #[test]
    fn glides() {
        let mut g = Glide::default();
        g.to(100.0);
        let (mut now, mut last) = (1.0, 0.0);
        while g.step(now, 0.1) {
            assert!(g.value() > last && g.value() < 100.0);
            last = g.value();
            now += 1.0 / 60.0;
        }
        assert_eq!(g.value(), 100.0);
        assert!(now < 2.0);
    }
}
