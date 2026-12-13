//! Lowers the drawing resolution when a device cannot keep up.

pub struct Governor {
    pub scale: f32,
    frames: u32,
    elapsed: f32,
    slow: u32,
    grace: f32,
    pub fps: f32,
}

impl Default for Governor {
    fn default() -> Self {
        Self { scale: 1.0, frames: 0, elapsed: 0.0, slow: 0, grace: 2.0, fps: 0.0 }
    }
}

impl Governor {
    pub const LOWEST: f32 = 0.55;

    /// Ignore the next `seconds`, for moments that are busy for other reasons.
    pub fn pause(&mut self, seconds: f32) {
        self.grace = self.grace.max(seconds);
        self.frames = 0;
        self.elapsed = 0.0;
    }

    /// Returns true when the scale changed.
    pub fn frame(&mut self, dt: f32) -> bool {
        if dt > 0.25 {
            // Tab was hidden or the machine slept. Says nothing about speed.
            self.pause(1.0);
            return false;
        }
        if self.grace > 0.0 {
            self.grace -= dt;
            return false;
        }
        self.frames += 1;
        self.elapsed += dt;
        if self.elapsed < 1.0 {
            return false;
        }
        self.fps = self.frames as f32 / self.elapsed;
        self.frames = 0;
        self.elapsed = 0.0;
        self.slow = if self.fps < 50.0 { self.slow + 1 } else { 0 };
        // Two slow seconds in a row, so one hiccup never costs sharpness.
        if self.slow < 2 || self.scale <= Self::LOWEST {
            return false;
        }
        self.slow = 0;
        self.grace = 0.5;
        self.scale = (self.scale * if self.fps < 30.0 { 0.75 } else { 0.87 }).max(Self::LOWEST);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(g: &mut Governor, fps: f32, seconds: f32) {
        for _ in 0..(fps * seconds) as u32 {
            g.frame(1.0 / fps);
        }
    }

    #[test]
    fn fast_devices_keep_full_sharpness() {
        let mut g = Governor::default();
        run(&mut g, 60.0, 30.0);
        assert_eq!(g.scale, 1.0);
    }

    #[test]
    fn slow_devices_step_down_to_a_floor() {
        let mut g = Governor::default();
        run(&mut g, 25.0, 60.0);
        assert_eq!(g.scale, Governor::LOWEST);
    }

    #[test]
    fn one_hiccup_changes_nothing() {
        let mut g = Governor::default();
        run(&mut g, 60.0, 5.0);
        run(&mut g, 20.0, 1.0);
        run(&mut g, 60.0, 5.0);
        g.frame(3.0);
        run(&mut g, 60.0, 5.0);
        assert_eq!(g.scale, 1.0);
    }
}
