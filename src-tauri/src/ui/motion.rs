use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringSpec {
    pub omega: f32,
    pub zeta: f32,
}

impl SpringSpec {
    pub const fn new(omega: f32, zeta: f32) -> Self {
        Self { omega, zeta }
    }

    pub fn sample(&self, x0: f32, v0: f32, target: f32, t: f32) -> (f32, f32) {
        let (w, z, d) = (self.omega, self.zeta, x0 - target);
        if t <= 0.0 {
            return (x0, v0);
        }
        if (z - 1.0).abs() < 1e-3 {
            let c = v0 + w * d;
            let e = (-w * t).exp();
            return (target + (d + c * t) * e, (c - w * (d + c * t)) * e);
        }
        if z < 1.0 {
            let wd = w * (1.0 - z * z).sqrt();
            let e = (-z * w * t).exp();
            let b = (v0 + z * w * d) / wd;
            let (s, c) = (wd * t).sin_cos();
            let x = e * (d * c + b * s);
            let v = -z * w * x + e * wd * (b * c - d * s);
            return (target + x, v);
        }
        let q = w * (z * z - 1.0).sqrt();
        let (r1, r2) = (-z * w + q, -z * w - q);
        let c2 = (v0 - r1 * d) / (r2 - r1);
        let c1 = d - c2;
        let (e1, e2) = ((r1 * t).exp(), (r2 * t).exp());
        (target + c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
    }

    pub fn settle(&self, eps: f32) -> f32 {
        let decay = if self.zeta <= 1.0 {
            self.zeta * self.omega
        } else {
            self.omega * (self.zeta - (self.zeta * self.zeta - 1.0).sqrt())
        };
        -eps.ln() / decay.max(1e-3)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Animated {
    pub spring: SpringSpec,
    from: f32,
    velocity: f32,
    pub target: f32,
    pub value: f32,
    pub vel: f32,
    start: Instant,
    instant: bool,
}

impl Animated {
    pub fn new(v: f32) -> Self {
        Self {
            spring: SpringSpec::new(18.0, 0.85),
            from: v,
            velocity: 0.0,
            target: v,
            value: v,
            vel: 0.0,
            start: Instant::now(),
            instant: true,
        }
    }

    pub fn snap(&mut self, v: f32) {
        self.from = v;
        self.velocity = 0.0;
        self.target = v;
        self.value = v;
        self.vel = 0.0;
        self.instant = true;
    }

    pub fn go(&mut self, now: Instant, target: f32, spec: Option<SpringSpec>) {
        if (self.target - target).abs() < 0.05 && (!self.instant || (self.value - target).abs() < 0.05) {
            return;
        }
        let Some(spec) = spec else {
            self.snap(target);
            return;
        };
        let (x, v) = self.sample_at(now);
        self.spring = spec;
        self.from = x;
        self.velocity = v;
        self.target = target;
        self.value = x;
        self.vel = v;
        self.start = now;
        self.instant = (x - target).abs() < 0.05 && v.abs() < 0.5;
        if self.instant {
            self.value = target;
            self.vel = 0.0;
        }
    }

    fn sample_at(&self, now: Instant) -> (f32, f32) {
        if self.instant {
            return (self.target, 0.0);
        }
        let t = now.saturating_duration_since(self.start).as_secs_f32();
        if t > self.spring.settle(0.0005) {
            return (self.target, 0.0);
        }
        self.spring.sample(self.from, self.velocity, self.target, t)
    }

    pub fn tick(&mut self, now: Instant) -> bool {
        if self.instant {
            self.value = self.target;
            self.vel = 0.0;
            return false;
        }
        let t = now.saturating_duration_since(self.start).as_secs_f32();
        if t > self.spring.settle(0.0005) {
            self.value = self.target;
            self.vel = 0.0;
            self.instant = true;
            return false;
        }
        let (x, v) = self.spring.sample(self.from, self.velocity, self.target, t);
        self.value = x;
        self.vel = v;
        true
    }

    pub fn is_moving(&self) -> bool {
        !self.instant
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MotionStyle {
    #[default]
    Springy,
    Calm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MotionSpeed {
    Relaxed,
    #[default]
    Normal,
    Snappy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Motion {
    pub style: MotionStyle,
    pub speed: MotionSpeed,
}

impl Motion {
    fn k(self) -> f32 {
        match self.speed {
            MotionSpeed::Relaxed => 0.78,
            MotionSpeed::Normal => 1.0,
            MotionSpeed::Snappy => 1.35,
        }
    }

    fn spec(self, omega: f32, zeta: f32) -> Option<SpringSpec> {
        let z = if self.style == MotionStyle::Calm { 1.0 } else { zeta };
        Some(SpringSpec::new(omega * self.k(), z))
    }

    pub fn panel(self) -> Option<SpringSpec> {
        self.spec(18.5, 0.80)
    }

    pub fn retreat(self) -> Option<SpringSpec> {
        self.spec(22.0, 1.0)
    }

    pub fn follow(self) -> Option<SpringSpec> {
        self.spec(24.0, 0.84)
    }

    pub fn bloom(self) -> Duration {
        Duration::from_secs_f32(0.38 / self.k())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ClickRipple {
    pub clip: super::RectF,
    pub clip_rad: f32,
    pub cx: f32,
    pub cy: f32,
    pub max_r: f32,
    pub start: Instant,
    pub dur: Duration,
    pub color: super::Rgba,
}

impl ClickRipple {
    pub fn progress(&self, now: Instant) -> Option<f32> {
        let el = now.saturating_duration_since(self.start).as_secs_f32();
        let total = self.dur.as_secs_f32().max(0.05);
        if el >= total {
            None
        } else {
            Some((el / total).clamp(0.0, 1.0))
        }
    }
}
