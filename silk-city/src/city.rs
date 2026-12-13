//! Turns a year of days into a city: where each tower stands, how tall it is,
//! the light it spills on the cloth, and which one is under the cursor.

use loom::camera::Camera;
use loom::gpu::Attribute;
use loom::math::{add_scaled, hash};

pub const MAX_DAYS: usize = 400;
pub const LIGHT_W: usize = 128;
pub const LIGHT_H: usize = 48;
/// Floats per tower piece.
pub const PIECE: usize = 8;

/// Corner and normal per vertex, then two groups of four per tower piece.
pub const ATTRIBUTES: [Attribute; 4] = [
    Attribute { slot: 0, floats: 3, per_instance: 0 },
    Attribute { slot: 1, floats: 3, per_instance: 0 },
    Attribute { slot: 2, floats: 4, per_instance: 1 },
    Attribute { slot: 3, floats: 4, per_instance: 1 },
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Day {
    pub x: f32,
    pub z: f32,
    pub level: f32,
    pub height: f32,
    pub count: f32,
}

#[derive(Default)]
pub struct City {
    pub days: Vec<Day>,
    pub best: Option<usize>,
    first_weekday: usize,
    middle: f32,
}

impl City {
    /// `data` holds level (0..4) and count for each day, oldest first.
    pub fn new(data: &[[f32; 2]], first_weekday: usize) -> Self {
        let data = &data[..data.len().min(MAX_DAYS)];
        let weeks = (data.len() + first_weekday).div_ceil(7);
        let middle = (weeks.max(1) - 1) as f32 / 2.0;
        let most = data.iter().fold(1.0f32, |m, d| m.max(d[1]));
        let days: Vec<Day> = data
            .iter()
            .enumerate()
            .map(|(i, &[level, count])| {
                let slot = i + first_weekday;
                let (x, z) = ((slot / 7) as f32 - middle, (slot % 7) as f32 - 3.0);
                let height = if level < 0.5 {
                    // A day off still has its plot of land.
                    0.14
                } else {
                    (level * level * 0.17 + level * 0.15) * (0.8 + 0.4 * (count / most).sqrt())
                };
                Day { x, z, level, height, count }
            })
            .collect();
        let best = (0..days.len())
            .filter(|&i| days[i].count > 0.0)
            .max_by(|&a, &b| days[a].count.total_cmp(&days[b].count));
        Self { days, best, first_weekday, middle }
    }

    /// Box pieces for the GPU: plain blocks, stepped towers, and a few antennas.
    pub fn pieces(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.days.len() * PIECE);
        for (i, d) in self.days.iter().enumerate() {
            let mut piece = |width: f32, from: f32, to: f32| {
                out.extend([d.x, d.z, d.level, d.height, width, from, to, i as f32]);
            };
            if d.level > 2.5 {
                piece(0.58, 0.0, d.height * 0.8);
                piece(0.4, d.height * 0.8, d.height);
            } else {
                piece(0.56, 0.0, d.height);
            }
            if d.level > 3.5 && (Some(i) == self.best || hash(d.x * 3.7, d.z) > 0.55) {
                piece(0.03, d.height, d.height * 1.2);
            }
        }
        out
    }

    /// Soft light around each tower, covering 64 by 24 units of cloth.
    pub fn light_map(&self) -> Vec<f32> {
        let mut map = vec![0.0; LIGHT_W * LIGHT_H];
        for d in self.days.iter().filter(|d| d.level > 0.5) {
            for (i, texel) in map.iter_mut().enumerate() {
                let x = ((i % LIGHT_W) as f32 + 0.5) / 2.0 - 32.0 - d.x;
                let z = ((i / LIGHT_W) as f32 + 0.5) / 2.0 - 12.0 - d.z;
                let r = x * x + z * z;
                if r < 60.0 {
                    *texel += d.level * (0.16 * (-r / 0.7).exp() + 0.022 * (-r / 7.0).exp());
                }
            }
        }
        map
    }

    fn at(&self, x: f32, z: f32) -> Option<usize> {
        let (week, weekday) = ((x + self.middle).round(), z.round() + 3.0);
        if week < 0.0 || !(0.0..=6.0).contains(&weekday) {
            return None;
        }
        let i = (week as usize * 7 + weekday as usize).checked_sub(self.first_weekday)?;
        (i < self.days.len()).then_some(i)
    }

    /// The tower seen at a screen point, if any. Days without work are not picked.
    pub fn pick(&self, cam: &Camera, x: f32, y: f32) -> Option<usize> {
        let ray = cam.ray(x, y);
        let mut t = 6.0;
        while t < 90.0 {
            let p = add_scaled(cam.eye, ray, t);
            if p[1] < -0.3 {
                break;
            }
            if let Some(i) = self.at(p[0], p[2]) {
                let d = &self.days[i];
                let inside = (p[0] - d.x).abs() < 0.32 && (p[2] - d.z).abs() < 0.32;
                if inside && d.level > 0.5 && p[1] < d.height {
                    return Some(i);
                }
            }
            t += 0.05;
        }
        None
    }
}

/// A unit box without its underside: position and normal per corner.
pub fn unit_box() -> Vec<f32> {
    const FACES: [[[f32; 3]; 3]; 5] = [
        [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]],
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]],
        [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]],
        [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
    ];
    const CORNERS: [[f32; 2]; 6] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let mut out = Vec::with_capacity(5 * 6 * 6);
    for [n, a, b] in FACES {
        for [s, t] in CORNERS {
            out.extend((0..3).map(|k| (n[k] + a[k] * s + b[k] * t) / 2.0));
            out.extend(n);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use loom::camera::Orbit;

    fn year() -> City {
        let mut data = vec![[0.0, 0.0]; 371];
        data[100] = [2.0, 5.0];
        data[200] = [4.0, 51.0];
        City::new(&data, 0)
    }

    #[test]
    fn days_fall_into_weeks() {
        let c = City::new(&vec![[0.0, 0.0]; 365], 3);
        assert_eq!(c.days[0].z, 0.0, "starts mid-week");
        assert_eq!(c.days[4].x - c.days[3].x, 1.0, "a new week starts a new column");
        assert_eq!(c.days[4].z, -3.0);
    }

    #[test]
    fn city_is_centred() {
        let c = year();
        assert_eq!(c.days[0].x, -c.days[370].x);
    }

    #[test]
    fn best_day_is_the_busiest() {
        assert_eq!(year().best, Some(200));
        assert_eq!(City::new(&[[0.0, 0.0]; 20], 0).best, None);
        assert_eq!(City::new(&[], 0).best, None);
    }

    #[test]
    fn every_day_has_a_plot_and_busy_days_are_stepped() {
        // 369 plots, one plain block, one tower in two steps with an antenna
        assert_eq!(year().pieces().len() / PIECE, 369 + 1 + 3);
    }

    #[test]
    fn picking_finds_the_tower_under_the_cursor() {
        let c = year();
        let cam = Orbit { target: [0.0, 1.0, 0.0], yaw: -0.8, pitch: 0.2, distance: 31.0, fov: 0.47, aspect: 1.6, shift: [0.0; 2] }.camera();
        let d = c.days[200];
        let s = cam.project([d.x, d.height * 0.5, d.z]);
        assert_eq!(c.pick(&cam, s[0], s[1]), Some(200));
        assert_eq!(c.pick(&cam, 0.0, 0.95), None);
    }

    #[test]
    fn too_much_data_is_cut_not_crashed() {
        assert_eq!(City::new(&vec![[1.0, 1.0]; 5000], 6).days.len(), MAX_DAYS);
    }
}
