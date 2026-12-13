//! Easing and smoothing that behave the same at 60 and 120 frames a second.

/// Smooth 0..1 ramp with no jolt at either end.
pub fn ramp(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Fast start, long soft landing.
pub fn settle(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powf(2.6)
}

/// A value that glides towards its target. `rate` is how eager it is, per second.
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    pub value: f32,
    pub target: f32,
    rate: f32,
}

impl Glide {
    pub const fn new(value: f32, rate: f32) -> Self {
        Self { value, target: value, rate }
    }

    pub fn step(&mut self, dt: f32) -> f32 {
        self.value += (self.target - self.value) * (1.0 - (-dt * self.rate).exp());
        if (self.target - self.value).abs() < 1e-5 {
            self.value = self.target;
        }
        self.value
    }

    pub fn jump(&mut self) {
        self.value = self.target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramp_is_clamped_and_centred() {
        assert_eq!(ramp(0.0, 1.0, -3.0), 0.0);
        assert_eq!(ramp(0.0, 1.0, 9.0), 1.0);
        assert!((ramp(2.0, 4.0, 3.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn glide_does_not_depend_on_frame_rate() {
        let (mut a, mut b) = (Glide::new(0.0, 5.0), Glide::new(0.0, 5.0));
        a.target = 1.0;
        b.target = 1.0;
        for _ in 0..30 {
            a.step(1.0 / 60.0);
        }
        for _ in 0..60 {
            b.step(1.0 / 120.0);
        }
        assert!((a.value - b.value).abs() < 1e-4);
    }
}
