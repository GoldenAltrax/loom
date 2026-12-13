//! Puts the effects together and draws a frame.

use crate::city::{self, City};
use loom::camera::{Camera, Orbit};
use loom::gpu::*;
use loom::math::lerp;
use loom::motion::{settle, Glide};
use loom::quality::Governor;
use loom::swell::{self, Swell};

const THREADS: u32 = 26;
const GLOW_STEPS: usize = 6;
const OPENING_SECONDS: f32 = 3.2;

macro_rules! shader {
    ($name:literal) => {
        include_str!(concat!("shaders/", $name, ".glsl"))
    };
}

struct Programs {
    silk: Program,
    city: Program,
    sky: Program,
    beam: Program,
    gather: Program,
    shrink: Program,
    spread: Program,
    develop: Program,
}

struct Meshes {
    cloth: Mesh,
    towers: Mesh,
    cover: Mesh,
    quad: Mesh,
    strand: Mesh,
}

struct Step {
    target: Target,
    width: u32,
    height: u32,
}

/// Everything that has to be rebuilt when the canvas changes size.
struct Targets {
    width: u32,
    height: u32,
    /// With smooth edges, and what it is averaged into. Packed, because four copies of every
    /// pixel is more than anything else here asks of the GPU's memory.
    scene: Target,
    smooth: Target,
    /// For views with no edges: drawn straight into.
    flat: Target,
    mirror: Target,
    glow: Vec<Step>,
}

/// What can be changed from the page. See `setting` in lib.rs.
pub struct Settings {
    pub reflections: bool,
    pub threads: bool,
    pub horizon: bool,
    pub glow: bool,
    pub speed: f32,
    pub brightness: f32,
    pub tone: [f32; 3],
}

pub struct Scene<G: Gpu> {
    gpu: G,
    programs: Programs,
    meshes: Meshes,
    swell_map: Texture,
    light_map: Texture,
    targets: Option<Targets>,
    size: (u32, u32),
    samples: u32,
    pieces: u32,
    city: City,
    camera: Option<Camera>,
    swell: Swell,
    time: f32,
    opening: f32,
    cursor: Option<[f32; 2]>,
    lean: [Glide; 2],
    tilt: Glide,
    rise: Glide,
    light: Glide,
    shade: Glide,
    travel: Glide,
    gather: Glide,
    gather_at: [f32; 3],
    started: bool,
    warm: bool,
    still: bool,
    resting: bool,
    pub highlighted: Option<usize>,
    pub settings: Settings,
    pub governor: Governor,
}

impl<G: Gpu> Scene<G> {
    /// `lite` uses a coarser cloth and cheaper edge smoothing, for phones.
    pub fn new(mut gpu: G, lite: bool) -> Self {
        let shared = shader!("shared");
        let cover = shader!("cover.vert");
        let programs = Programs {
            silk: gpu.program(shared, shader!("silk.vert"), shader!("silk.frag")),
            city: gpu.program(shared, shader!("city.vert"), shader!("city.frag")),
            sky: gpu.program(shared, cover, shader!("sky.frag")),
            beam: gpu.program(shared, shader!("beam.vert"), shader!("beam.frag")),
            gather: gpu.program(shared, shader!("gather.vert"), shader!("gather.frag")),
            shrink: gpu.program(shared, cover, shader!("shrink.frag")),
            spread: gpu.program(shared, cover, shader!("spread.frag")),
            develop: gpu.program(shared, cover, shader!("develop.frag")),
        };
        let (cells, indices) = if lite { cloth_grid(170, 230) } else { cloth_grid(340, 300) };
        let pair = [Attribute { slot: 0, floats: 2, per_instance: 0 }];
        let flat = |gpu: &mut G, vertices: &[f32], strip| {
            gpu.mesh(&MeshDesc { attributes: &pair, vertices, instances: &[], indices: &[], strip })
        };
        let strand: Vec<f32> = (0..=96).flat_map(|i| [i as f32 / 96.0, -1.0, i as f32 / 96.0, 1.0]).collect();
        let meshes = Meshes {
            cloth: gpu.mesh(&MeshDesc { attributes: &pair, vertices: &cells, instances: &[], indices: &indices, strip: false }),
            towers: gpu.mesh(&MeshDesc {
                attributes: &city::ATTRIBUTES,
                vertices: &city::unit_box(),
                instances: &[0.0; city::PIECE],
                indices: &[],
                strip: false,
            }),
            cover: flat(&mut gpu, &[-1.0, -1.0, 3.0, -1.0, -1.0, 3.0], false),
            quad: flat(&mut gpu, &[-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0], true),
            strand: flat(&mut gpu, &strand, true),
        };
        let swell = Swell::default();
        let swell_map = gpu.texture(swell::COLS as u32, swell::ROWS as u32, Format::Rgba16);
        gpu.upload(swell_map, &swell.texels);
        let light_map = gpu.texture(city::LIGHT_W as u32, city::LIGHT_H as u32, Format::R16);
        Self {
            gpu,
            programs,
            meshes,
            swell_map,
            light_map,
            targets: None,
            size: (0, 0),
            samples: if lite { 2 } else { 4 },
            pieces: 0,
            city: City::default(),
            camera: None,
            swell,
            time: 6.0,
            opening: 0.0,
            cursor: None,
            lean: [Glide::new(0.0, 2.2); 2],
            tilt: Glide::new(0.0, 5.0),
            rise: Glide::new(0.0, 5.0),
            light: Glide::new(1.0, 4.0),
            shade: Glide::new(1.0, 5.0),
            travel: Glide::new(0.0, 3.5),
            gather: Glide::new(0.0, 2.0),
            gather_at: [0.0; 3],
            started: false,
            warm: false,
            still: false,
            resting: false,
            highlighted: None,
            settings: Settings {
                reflections: true,
                threads: true,
                horizon: true,
                glow: true,
                speed: 1.0,
                brightness: 1.0,
                tone: [1.0; 3],
            },
            governor: Governor::default(),
        }
    }

    pub fn set_days(&mut self, data: &[[f32; 2]], first_weekday: usize) {
        self.city = City::new(data, first_weekday);
        let pieces = self.city.pieces();
        self.pieces = (pieces.len() / city::PIECE) as u32;
        self.gpu.set_instances(self.meshes.towers, &pieces);
        self.gpu.upload(self.light_map, &self.city.light_map());
        self.highlighted = None;
    }

    pub fn city(&self) -> &City {
        &self.city
    }

    pub fn set_size(&mut self, width: u32, height: u32) {
        self.size = (width.max(1), height.max(1));
    }

    pub fn set_still(&mut self, still: bool) {
        self.still = still;
    }

    /// The page is drawing fewer frames on purpose, so they say nothing about the device.
    pub fn set_resting(&mut self, resting: bool) {
        self.resting = resting;
    }

    pub fn set_swell(&mut self, strength: f32) {
        self.swell.strength = strength.clamp(0.0, 2.0);
    }

    pub fn point(&mut self, x: f32, y: f32) {
        self.cursor = Some([x, y]);
        self.lean[0].target = x;
        self.lean[1].target = y;
    }

    /// Where the scene should be heading. It glides there by itself.
    pub fn pose(&mut self, tilt: f32, rise: f32, light: f32, shade: f32) {
        self.tilt.target = tilt;
        self.rise.target = if self.pieces > 0 { rise } else { 0.0 };
        self.light.target = light;
        self.shade.target = shade;
    }

    pub fn travel(&mut self, x: f32) {
        self.travel.target = x.clamp(-26.0, 26.0);
    }

    pub fn gather(&mut self, x: f32, y: f32, half_width: f32, amount: f32) {
        self.gather_at = [x, y, half_width];
        self.gather.target = amount;
    }

    pub fn pick(&self, x: f32, y: f32) -> Option<usize> {
        if self.rise.value < 0.8 || self.tilt.value < 0.75 {
            return None;
        }
        self.city.pick(self.camera.as_ref()?, x, y)
    }

    /// How far up the city is. A glide never quite lands, so the last sliver, which is
    /// still below the cloth, counts as gone.
    fn risen(&self) -> f32 {
        if self.rise.value < 0.003 { 0.0 } else { self.rise.value }
    }

    /// Draws one frame. Returns false while the shaders are still compiling.
    pub fn frame(&mut self, dt: f32) -> bool {
        if !self.gpu.ready() {
            return false;
        }
        self.animate(dt);
        if self.targets.as_ref().is_none_or(|t| (t.width, t.height) != self.size) {
            self.rebuild_targets();
        }
        let camera = self.place_camera();
        self.camera = Some(camera);
        self.update_swell(&camera, dt);
        if !self.warm {
            self.warm = true;
            self.warm_up(&camera);
        }
        self.draw(&camera);
        true
    }

    fn animate(&mut self, dt: f32) {
        let glides = [
            &mut self.tilt, &mut self.rise, &mut self.light, &mut self.shade, &mut self.travel, &mut self.gather,
        ];
        let jump = self.still || !self.started;
        for g in glides {
            if jump {
                g.jump();
            } else {
                g.step(dt);
            }
        }
        if !self.started {
            self.started = true;
            self.governor.pause(OPENING_SECONDS + 2.0);
        }
        if self.still {
            self.opening = 1.0;
            return;
        }
        for g in &mut self.lean {
            g.step(dt);
        }
        self.time += dt * self.settings.speed;
        // Nobody should wait for a curtain they have already scrolled past.
        self.opening = if self.tilt.value > 0.2 { 1.0 } else { (self.opening + dt / OPENING_SECONDS).min(1.0) };
        if self.resting {
            self.governor.pause(1.0);
        } else {
            self.governor.frame(dt);
        }
    }

    fn place_camera(&self) -> Camera {
        let u = self.tilt.value;
        let aspect = self.size.0 as f32 / self.size.1 as f32;
        let tall = aspect < 1.0;
        let pick = |wide: f32, narrow: f32| if tall { narrow } else { wide };
        let lean = [self.lean[0].value, self.lean[1].value];
        Orbit {
            target: [self.travel.value * u, pick(1.2, 0.0) * u, 0.0],
            yaw: (pick(-0.8, -0.5) + lean[0] * 0.05) * u,
            pitch: lerp(1.5706, pick(0.2, 0.36), u) - lean[1] * 0.02 * u,
            distance: lerp(pick(30.0, 36.0), pick(31.0, 32.0), u),
            fov: lerp(0.5, pick(0.47, 0.52), u),
            aspect,
            shift: [pick(0.1, 0.05) * u, pick(-0.24, -0.12) * u],
        }
        .camera()
    }

    fn update_swell(&mut self, camera: &Camera, dt: f32) {
        if self.still {
            return;
        }
        if let Some(p) = self.cursor.and_then(|c| camera.ground(c[0], c[1])) {
            self.swell.follow(p);
        }
        if self.swell.advance(dt) {
            self.gpu.upload(self.swell_map, &self.swell.texels);
        }
    }

    fn rebuild_targets(&mut self) {
        if let Some(old) = self.targets.take() {
            for t in [old.scene, old.smooth, old.flat, old.mirror].into_iter().chain(old.glow.into_iter().map(|s| s.target)) {
                self.gpu.free_target(t);
            }
        }
        let (width, height) = self.size;
        let (hw, hh) = ((width / 2).max(1), (height / 2).max(1));
        let plain = |width, height| TargetDesc { width, height, samples: 0, depth: false, mips: false, packed: false };
        let scene = self.gpu.target(TargetDesc { samples: self.samples, depth: true, packed: true, ..plain(width, height) });
        let smooth = self.gpu.target(TargetDesc { packed: true, ..plain(width, height) });
        let flat = self.gpu.target(TargetDesc { depth: true, ..plain(width, height) });
        let mirror = self.gpu.target(TargetDesc { depth: true, mips: true, ..plain(hw, hh) });
        let mut glow = Vec::with_capacity(GLOW_STEPS);
        let (mut w, mut h) = (hw, hh);
        while glow.len() < GLOW_STEPS && (glow.is_empty() || w.min(h) > 8) {
            glow.push(Step { target: self.gpu.target(plain(w, h)), width: w, height: h });
            (w, h) = ((w / 2).max(1), (h / 2).max(1));
        }
        self.targets = Some(Targets { width, height, scene, smooth, flat, mirror, glow });
    }

    fn write_frame_values(&mut self, cam: &Camera) {
        let s = &self.settings;
        let on = |b: bool| b as u32 as f32;
        let (w, h) = self.size;
        let tilt = self.tilt.value;
        let beam = self.city.best.map_or([0.0; 4], |i| {
            let d = &self.city.days[i];
            [d.x, d.height, d.z, on(s.glow)]
        });
        let hot = self.highlighted.map_or(-9.0, |i| i as f32);
        let with = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
        let rows: [[f32; 4]; 12] = [
            with(cam.eye, self.time),
            with(cam.right, tilt),
            with(cam.up, self.risen()),
            with(cam.back, settle(self.opening)),
            [cam.focal, cam.aspect, cam.shift[0], cam.shift[1]],
            [-1.4, cam.horizon(92.0, 1.35), lerp(1.0, 1.7, tilt), self.shade.value],
            [w as f32, h as f32, self.lean[0].value, self.lean[1].value],
            [self.swell.head[0], 3.5, self.swell.head[1], hot],
            with(s.tone, self.light.value * s.brightness),
            [on(s.reflections), on(s.threads), on(s.horizon), on(s.glow)],
            beam,
            with(self.gather_at, self.gather.value),
        ];
        let mut data = [0.0; 64];
        data[..16].copy_from_slice(&cam.view);
        for (i, row) in rows.iter().enumerate() {
            data[16 + i * 4..20 + i * 4].copy_from_slice(row);
        }
        self.gpu.frame_values(&data);
    }

    /// Draws every effect once where nobody sees it. Graphics drivers finish preparing a shader
    /// on first use, which would otherwise be a stutter the first time the city comes up.
    fn warm_up(&mut self, cam: &Camera) {
        self.write_frame_values(cam);
        let Some(t) = &self.targets else { return };
        let (gpu, p, m) = (&mut self.gpu, &self.programs, &self.meshes);
        let (w, h) = self.size;
        gpu.bind(0, self.swell_map);
        gpu.bind(1, self.light_map);
        let spare = gpu.target_texture(t.glow[0].target);
        gpu.bind(2, spare);
        gpu.draw_values([1.0, 0.0, 0.0, 0.0]);
        for (target, w, h) in [(t.mirror, (w / 2).max(1), (h / 2).max(1)), (t.scene, w, h), (t.flat, w, h)] {
            gpu.begin(target, w, h, true);
            gpu.draw(p.city, m.towers, 1, Mode::Solid);
            if target == t.mirror {
                continue;
            }
            gpu.draw(p.silk, m.cloth, 1, Mode::Solid);
            gpu.draw(p.sky, m.cover, 1, Mode::Backdrop);
            gpu.draw(p.gather, m.strand, THREADS, Mode::Light);
        }
        if let Some(step) = t.glow.last() {
            gpu.begin(step.target, step.width, step.height, true);
            gpu.draw(p.beam, m.quad, 1, Mode::CoverAdd);
        }
    }

    fn draw(&mut self, cam: &Camera) {
        self.write_frame_values(cam);
        let city = self.risen() > 0.0 && self.pieces > 0;
        let Some(t) = &self.targets else { return };
        let (gpu, p, m) = (&mut self.gpu, &self.programs, &self.meshes);
        let (w, h) = self.size;
        gpu.bind(0, self.swell_map);
        gpu.bind(1, self.light_map);
        let mirror = gpu.target_texture(t.mirror);

        if city && self.settings.reflections {
            gpu.draw_values([-1.0, 0.0, 0.0, 0.0]);
            gpu.begin(t.mirror, (w / 2).max(1), (h / 2).max(1), true);
            gpu.draw(p.city, m.towers, self.pieces, Mode::Solid);
            gpu.blur_chain(t.mirror);
        }
        gpu.bind(2, mirror);
        // Seen from straight above, the cloth fills the view and has no outline to smooth.
        let outlines = self.tilt.value > 0.0 || city;
        let packed = outlines as u32 as f32;
        gpu.draw_values([1.0, packed, 0.0, 0.0]);
        gpu.begin(if outlines { t.scene } else { t.flat }, w, h, true);
        if city {
            // Before the cloth, so nothing is shaded and then covered up.
            gpu.draw(p.city, m.towers, self.pieces, Mode::Solid);
        }
        gpu.draw(p.silk, m.cloth, 1, Mode::Solid);
        if self.tilt.value > 0.2 {
            gpu.draw(p.sky, m.cover, 1, Mode::Backdrop);
        }
        if outlines {
            gpu.resolve(t.scene, t.smooth, w, h);
        } else if self.gather.value > 0.004 {
            gpu.draw(p.gather, m.strand, THREADS, Mode::Light);
        }

        let view = gpu.target_texture(if outlines { t.smooth } else { t.flat });
        if self.settings.glow {
            let (mut source, mut sw, mut sh) = (view, w, h);
            for (i, step) in t.glow.iter().enumerate() {
                let reach = if i == 0 { 0.5 } else { 1.0 };
                gpu.bind(2, source);
                gpu.draw_values([reach / sw as f32, reach / sh as f32, (i == 0) as u32 as f32, if i == 0 { packed } else { 0.0 }]);
                gpu.begin(step.target, step.width, step.height, true);
                gpu.draw(p.shrink, m.cover, 1, Mode::Cover);
                (source, sw, sh) = (gpu.target_texture(step.target), step.width, step.height);
            }
            for pair in t.glow.windows(2).rev() {
                let (big, small) = (&pair[0], &pair[1]);
                let texture = gpu.target_texture(small.target);
                gpu.bind(2, texture);
                gpu.draw_values([1.0 / small.width as f32, 1.0 / small.height as f32, 0.0, 0.0]);
                gpu.begin(big.target, big.width, big.height, false);
                gpu.draw(p.spread, m.cover, 1, Mode::CoverAdd);
            }
            // Added to the glow, since light cannot be added to packed values. Nothing ever stands
            // in front of it: it starts at the top of the tallest tower, and the camera is higher.
            if self.rise.value > 0.9 && self.city.best.is_some() {
                gpu.draw(p.beam, m.quad, 1, Mode::CoverAdd);
            }
        }
        gpu.bind(2, view);
        gpu.draw_values([0.0, 0.0, 0.0, packed]);
        let glow = gpu.target_texture(t.glow[0].target);
        gpu.bind(3, glow);
        gpu.begin(Target::SCREEN, w, h, true);
        gpu.draw(p.develop, m.cover, 1, Mode::Cover);
    }
}

fn cloth_grid(cols: u32, rows: u32) -> (Vec<f32>, Vec<u32>) {
    let mut cells = Vec::with_capacity(((cols + 1) * (rows + 1) * 2) as usize);
    for z in 0..=rows {
        for x in 0..=cols {
            cells.extend([x as f32 / cols as f32 * 2.0 - 1.0, z as f32 / rows as f32]);
        }
    }
    let mut indices = Vec::with_capacity((cols * rows * 6) as usize);
    // In narrow strips, so the corners two rows share are still in the GPU's small cache.
    for strip in (0..cols).step_by(12) {
        for z in 0..rows {
            for x in strip..(strip + 12).min(cols) {
                let a = z * (cols + 1) + x;
                let b = a + cols + 1;
                indices.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
        }
    }
    (cells, indices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// A drawing layer that only takes notes, so the frame logic can run anywhere.
    #[derive(Default)]
    struct Log {
        next: u32,
        alive: i32,
        draws: Vec<(u32, u32)>,
        values: Vec<f32>,
    }
    #[derive(Clone, Default)]
    struct Fake(Rc<RefCell<Log>>);
    impl Fake {
        fn id(&self) -> u32 {
            let mut l = self.0.borrow_mut();
            l.next += 1;
            l.next
        }
    }
    impl Gpu for Fake {
        fn program(&mut self, _: &str, _: &str, _: &str) -> Program {
            Program(self.id())
        }
        fn ready(&mut self) -> bool {
            true
        }
        fn mesh(&mut self, _: &MeshDesc) -> Mesh {
            Mesh(self.id())
        }
        fn set_instances(&mut self, _: Mesh, _: &[f32]) {}
        fn texture(&mut self, _: u32, _: u32, _: Format) -> Texture {
            Texture(self.id())
        }
        fn upload(&mut self, _: Texture, data: &[f32]) {
            assert!(data.iter().all(|v| v.is_finite()));
        }
        fn target(&mut self, d: TargetDesc) -> Target {
            assert!(d.width > 0 && d.height > 0);
            self.0.borrow_mut().alive += 1;
            Target(self.id())
        }
        fn free_target(&mut self, _: Target) {
            self.0.borrow_mut().alive -= 1;
        }
        fn target_texture(&self, t: Target) -> Texture {
            Texture(t.0)
        }
        fn frame_values(&mut self, d: &[f32]) {
            self.0.borrow_mut().values = d.to_vec();
        }
        fn draw_values(&mut self, _: [f32; 4]) {}
        fn bind(&mut self, _: u32, _: Texture) {}
        fn begin(&mut self, _: Target, _: u32, _: u32, _: bool) {}
        fn draw(&mut self, p: Program, _: Mesh, n: u32, _: Mode) {
            self.0.borrow_mut().draws.push((p.0, n));
        }
        fn resolve(&mut self, _: Target, _: Target, _: u32, _: u32) {}
        fn blur_chain(&mut self, _: Target) {}
    }

    fn scene() -> (Scene<Fake>, Fake) {
        let fake = Fake::default();
        let mut s = Scene::new(fake.clone(), false);
        s.set_size(1440, 860);
        (s, fake)
    }

    #[test]
    fn the_city_is_only_drawn_when_it_is_up() {
        let (mut s, fake) = scene();
        s.set_days(&[[4.0, 9.0]; 365], 0);
        s.frame(0.016);
        fake.0.borrow_mut().draws.clear(); // the first frame warms everything up
        s.frame(0.016);
        let city = s.programs.city.0;
        assert!(fake.0.borrow().draws.iter().all(|d| d.0 != city));
        s.pose(1.0, 1.0, 1.0, 0.0);
        for _ in 0..240 {
            s.frame(0.016);
        }
        assert!(fake.0.borrow().draws.iter().any(|d| d.0 == city));
    }

    #[test]
    fn no_data_means_no_city() {
        let (mut s, fake) = scene();
        s.pose(1.0, 1.0, 1.0, 0.0);
        s.frame(0.016);
        fake.0.borrow_mut().draws.clear();
        s.frame(0.016);
        assert!(fake.0.borrow().draws.iter().all(|d| d.0 != s.programs.city.0));
    }

    #[test]
    fn the_city_is_gone_soon_after_it_leaves() {
        let (mut s, fake) = scene();
        s.set_days(&[[4.0, 9.0]; 365], 0);
        s.pose(1.0, 1.0, 1.0, 0.0);
        for _ in 0..240 {
            s.frame(0.016);
        }
        s.pose(0.0, 0.0, 1.0, 1.0);
        for _ in 0..80 {
            s.frame(0.016);
        }
        fake.0.borrow_mut().draws.clear();
        s.frame(0.016);
        assert!(fake.0.borrow().draws.iter().all(|d| d.0 != s.programs.city.0));
    }

    #[test]
    fn every_square_of_cloth_is_drawn_once() {
        let (cells, indices) = cloth_grid(50, 7);
        assert_eq!(cells.len(), 51 * 8 * 2);
        let mut first: Vec<u32> = indices.chunks(6).map(|c| c[0]).collect();
        first.sort_unstable();
        first.dedup();
        assert_eq!(first.len(), 50 * 7);
    }

    #[test]
    fn resizing_frees_the_old_targets() {
        let (mut s, fake) = scene();
        s.frame(0.016);
        let before = fake.0.borrow().alive;
        for w in [800, 1200, 1440] {
            s.set_size(w, 860);
            s.frame(0.016);
        }
        assert_eq!(fake.0.borrow().alive, before);
    }

    #[test]
    fn every_value_sent_to_the_gpu_is_a_number() {
        let (mut s, fake) = scene();
        s.set_days(&[[1.0, 2.0]; 90], 2);
        for i in 0..400 {
            let t = i as f32 / 400.0;
            s.pose(t, t, 1.0 - t, t);
            s.point((t * 40.0).sin() * 3.0, (t * 31.0).cos() * 3.0);
            s.frame(0.016);
            assert!(fake.0.borrow().values.iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn drawing_fewer_frames_on_purpose_keeps_full_sharpness() {
        let (mut s, _) = scene();
        s.set_resting(true);
        for _ in 0..30 * 60 {
            s.frame(1.0 / 30.0);
        }
        s.set_resting(false);
        for _ in 0..60 * 5 {
            s.frame(1.0 / 60.0);
        }
        assert_eq!(s.governor.scale, 1.0);
    }

    #[test]
    fn still_mode_goes_straight_to_the_end() {
        let (mut s, fake) = scene();
        s.frame(0.0);
        s.set_still(true);
        s.pose(1.0, 0.0, 0.5, 0.0);
        s.frame(0.0);
        assert_eq!(s.tilt.value, 1.0);
        assert_eq!(fake.0.borrow().values[31], 1.0, "curtain is already open");
    }
}
