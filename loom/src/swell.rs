//! A wide, heavily damped swell that follows the cursor across the cloth.
//!
//! The source is broad and slow on purpose: no sharp ripples and no bouncing.

pub const COLS: usize = 120;
pub const ROWS: usize = 72;
/// Size of one cell in world units.
pub const CELL: f32 = 0.5;

const STEP: f32 = 1.0 / 120.0;
const SPEED: f32 = 7.0;
const STIFFNESS: f32 = 1.5;
const DAMPING: f32 = 2.6;
const FOLLOW: f32 = 0.028;

pub struct Swell {
    height: Vec<f32>,
    velocity: Vec<f32>,
    /// Height and slope per cell, ready to upload as RGBA.
    pub texels: Vec<f32>,
    pub head: [f32; 2],
    target: Option<[f32; 2]>,
    pub strength: f32,
    owed: f32,
    calm: bool,
}

impl Default for Swell {
    fn default() -> Self {
        Self {
            height: vec![0.0; COLS * ROWS],
            velocity: vec![0.0; COLS * ROWS],
            texels: vec![0.0; COLS * ROWS * 4],
            head: [0.0; 2],
            target: None,
            strength: 0.9,
            owed: 0.0,
            calm: true,
        }
    }
}

impl Swell {
    pub fn follow(&mut self, p: [f32; 2]) {
        let p = [p[0].clamp(-28.0, 28.0), p[1].clamp(-16.0, 16.0)];
        if self.target.is_none() {
            // First contact: start here instead of sweeping in from the middle.
            self.head = p;
        }
        self.target = Some(p);
    }

    pub fn peak(&self) -> f32 {
        self.height.iter().fold(0.0, |m, h| m.max(h.abs()))
    }

    /// Advances in fixed steps. Returns true when `texels` changed.
    pub fn advance(&mut self, dt: f32) -> bool {
        self.owed = (self.owed + dt).min(STEP * 7.0);
        let mut moved = false;
        while self.owed >= STEP {
            self.owed -= STEP;
            moved |= self.step();
        }
        if moved {
            self.write_texels();
        }
        moved
    }

    fn step(&mut self) -> bool {
        let Some(target) = self.target else { return false };
        let dx = (target[0] - self.head[0]) * FOLLOW;
        let dz = (target[1] - self.head[1]) * FOLLOW;
        self.head = [self.head[0] + dx, self.head[1] + dz];
        let speed = dx.hypot(dz) / STEP;
        if speed < 0.01 && self.calm {
            return false;
        }
        let push = -self.strength * 2.6 * speed / (speed + 9.0);
        let cx = self.head[0] / CELL + COLS as f32 / 2.0 - 0.5;
        let cz = self.head[1] / CELL + ROWS as f32 / 2.0 - 0.5;
        let spread = SPEED / (CELL * CELL);
        let keep = 1.0 - DAMPING * STEP;

        for z in 1..ROWS - 1 {
            let rz = (z as f32 - cz) * CELL;
            for x in 1..COLS - 1 {
                let i = z * COLS + x;
                let h = self.height[i];
                let around = self.height[i - 1] + self.height[i + 1] + self.height[i - COLS] + self.height[i + COLS];
                let rx = (x as f32 - cx) * CELL;
                let r = rx * rx + rz * rz;
                let force = if r < 70.0 { push * (-r / 11.0).exp() } else { 0.0 };
                let a = spread * (around - 4.0 * h) - STIFFNESS * h + force;
                self.velocity[i] = (self.velocity[i] + a * STEP) * keep;
            }
        }
        let mut most = 0.0f32;
        for (h, v) in self.height.iter_mut().zip(&self.velocity) {
            *h += v * STEP;
            most = most.max(h.abs()).max(v.abs());
        }
        // Once it is too small to see, stop simulating until the cursor moves again.
        self.calm = most < 4e-4;
        true
    }

    fn write_texels(&mut self) {
        for z in 1..ROWS - 1 {
            for x in 1..COLS - 1 {
                let i = z * COLS + x;
                let t = &mut self.texels[i * 4..i * 4 + 3];
                t[0] = self.height[i];
                t[1] = (self.height[i + 1] - self.height[i - 1]) / (2.0 * CELL);
                t[2] = (self.height[i + COLS] - self.height[i - COLS]) / (2.0 * CELL);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn swept() -> Swell {
        let mut s = Swell::default();
        for i in 0..180 {
            let a = i as f32 / 180.0 * 12.0;
            s.follow([a.sin() * 9.0, (a * 0.7).cos() * 4.0]);
            s.advance(1.0 / 120.0);
        }
        s
    }

    #[test]
    fn still_cursor_leaves_the_cloth_alone() {
        let mut s = Swell::default();
        assert!(!s.advance(1.0));
        s.follow([5.0, 2.0]);
        s.advance(0.5);
        assert!(s.peak() < 1e-4);
    }

    #[test]
    fn fast_sweep_stays_gentle() {
        let peak = swept().peak();
        assert!(peak > 0.1 && peak < 0.6, "peak {peak}");
    }

    #[test]
    fn fades_away_and_then_rests() {
        let mut s = swept();
        for _ in 0..120 * 12 {
            s.advance(1.0 / 120.0);
        }
        assert!(s.peak() < 1e-3);
        assert!(!s.advance(1.0 / 60.0), "should stop simulating when calm");
    }
}
