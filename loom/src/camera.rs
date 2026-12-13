//! An orbit camera that can look straight down without flipping over.

use crate::math::{add_scaled, cross, dot, Mat4, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Orbit {
    pub target: Vec3,
    pub yaw: f32,
    /// Quarter turn looks straight down, zero looks level.
    pub pitch: f32,
    pub distance: f32,
    pub fov: f32,
    pub aspect: f32,
    /// Moves the picture on the screen, to leave room for text.
    pub shift: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub back: Vec3,
    pub focal: f32,
    pub aspect: f32,
    pub shift: [f32; 2],
    pub view: Mat4,
}

const NEAR: f32 = 1.0;
const FAR: f32 = 180.0;

impl Orbit {
    pub fn camera(&self) -> Camera {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        // Built from the angles rather than an "up" vector, so overhead is not a special case.
        let back = [sy * cp, sp, cy * cp];
        let right = [cy, 0.0, -sy];
        let up = cross(back, right);
        let eye = add_scaled(self.target, back, self.distance);
        let focal = 1.0 / (self.fov / 2.0).tan();

        let a = (FAR + NEAR) / (NEAR - FAR);
        let b = 2.0 * FAR * NEAR / (NEAR - FAR);
        let mut view = [0.0; 16];
        for c in 0..4 {
            let row = |v: Vec3| if c < 3 { v[c] } else { -dot(v, eye) };
            let (x, y, z) = (row(right), row(up), row(back));
            let w = -z;
            view[c * 4] = focal / self.aspect * x + self.shift[0] * w;
            view[c * 4 + 1] = focal * y + self.shift[1] * w;
            view[c * 4 + 2] = a * z + if c == 3 { b } else { 0.0 };
            view[c * 4 + 3] = w;
        }
        Camera { eye, right, up, back, focal, aspect: self.aspect, shift: self.shift, view }
    }
}

impl Camera {
    /// Direction through a point on the screen (-1..1 each way). Not normalised.
    pub fn ray(&self, x: f32, y: f32) -> Vec3 {
        let a = (x - self.shift[0]) * self.aspect / self.focal;
        let b = (y - self.shift[1]) / self.focal;
        let d = add_scaled(add_scaled([0.0; 3], self.right, a), self.up, b);
        add_scaled(d, self.back, -1.0)
    }

    /// Where a screen point lands on the ground, if it does.
    pub fn ground(&self, x: f32, y: f32) -> Option<[f32; 2]> {
        let d = self.ray(x, y);
        if d[1] > -0.02 {
            return None;
        }
        let p = add_scaled(self.eye, d, -self.eye[1] / d[1]);
        Some([p[0], p[2]])
    }

    /// Screen height at which the ground is `distance` away, capped at `limit`.
    pub fn horizon(&self, distance: f32, limit: f32) -> f32 {
        if self.up[1] < 0.01 {
            return limit;
        }
        ((self.back[1] - self.eye[1] / distance) / self.up[1] * self.focal + self.shift[1]).min(limit)
    }

    pub fn project(&self, p: Vec3) -> [f32; 2] {
        let m = &self.view;
        let row = |r: usize| m[r] * p[0] + m[r + 4] * p[1] + m[r + 8] * p[2] + m[r + 12];
        [row(0) / row(3), row(1) / row(3)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn orbit(pitch: f32) -> Orbit {
        Orbit {
            target: [2.0, 0.5, -1.0],
            yaw: -0.8,
            pitch,
            distance: 31.0,
            fov: 0.47,
            aspect: 1.6,
            shift: [0.1, -0.24],
        }
    }

    #[test]
    fn ground_and_project_are_inverses() {
        for pitch in [0.2, 0.7, 1.5706] {
            let cam = orbit(pitch).camera();
            let g = cam.ground(0.3, -0.5).unwrap();
            let s = cam.project([g[0], 0.0, g[1]]);
            assert!((s[0] - 0.3).abs() < 1e-3 && (s[1] + 0.5).abs() < 1e-3, "{pitch} {s:?}");
        }
    }

    #[test]
    fn looking_up_never_hits_the_ground() {
        assert!(orbit(0.1).camera().ground(0.0, 0.9).is_none());
    }

    #[test]
    fn overhead_horizon_is_the_limit() {
        assert_eq!(orbit(1.5706).camera().horizon(92.0, 1.35), 1.35);
    }
}
