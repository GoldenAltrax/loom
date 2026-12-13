//! WebGL2 drawing layer. The browser side lives in `assets/loom.js`.

use crate::gpu::*;

#[link(wasm_import_module = "loom")]
extern "C" {
    fn program(s: *const u8, sl: usize, v: *const u8, vl: usize, f: *const u8, fl: usize) -> u32;
    fn ready() -> u32;
    #[allow(clippy::too_many_arguments)]
    fn mesh(
        attrs: *const Attribute, na: usize, verts: *const f32, nv: usize,
        inst: *const f32, ni: usize, idx: *const u32, nx: usize, strip: u32,
    ) -> u32;
    fn set_instances(mesh: u32, data: *const f32, len: usize);
    fn texture(w: u32, h: u32, format: u32) -> u32;
    fn upload(texture: u32, data: *const f32, len: usize);
    fn target(w: u32, h: u32, samples: u32, depth: u32, mips: u32, packed: u32) -> u32;
    fn free_target(target: u32);
    fn frame_values(data: *const f32, len: usize);
    fn draw_values(a: f32, b: f32, c: f32, d: f32);
    fn bind(slot: u32, texture: u32);
    fn begin(target: u32, w: u32, h: u32, clear: u32);
    fn draw(program: u32, mesh: u32, instances: u32, mode: u32);
    fn resolve(from: u32, to: u32, w: u32, h: u32);
    fn blur_chain(target: u32);
}

pub struct WebGl;

// Every call hands the browser a pointer and length into memory that outlives the
// call; the browser side only reads, and never keeps the pointer.
impl Gpu for WebGl {
    fn program(&mut self, s: &str, v: &str, f: &str) -> Program {
        Program(unsafe { program(s.as_ptr(), s.len(), v.as_ptr(), v.len(), f.as_ptr(), f.len()) })
    }
    fn ready(&mut self) -> bool {
        unsafe { ready() != 0 }
    }
    fn mesh(&mut self, d: &MeshDesc) -> Mesh {
        Mesh(unsafe {
            mesh(
                d.attributes.as_ptr(), d.attributes.len(), d.vertices.as_ptr(), d.vertices.len(),
                d.instances.as_ptr(), d.instances.len(), d.indices.as_ptr(), d.indices.len(), d.strip as u32,
            )
        })
    }
    fn set_instances(&mut self, m: Mesh, data: &[f32]) {
        unsafe { set_instances(m.0, data.as_ptr(), data.len()) }
    }
    fn texture(&mut self, w: u32, h: u32, format: Format) -> Texture {
        Texture(unsafe { texture(w, h, format as u32) })
    }
    fn upload(&mut self, t: Texture, data: &[f32]) {
        unsafe { upload(t.0, data.as_ptr(), data.len()) }
    }
    fn target(&mut self, d: TargetDesc) -> Target {
        Target(unsafe { target(d.width, d.height, d.samples, d.depth as u32, d.mips as u32, d.packed as u32) })
    }
    fn free_target(&mut self, t: Target) {
        unsafe { free_target(t.0) }
    }
    fn target_texture(&self, t: Target) -> Texture {
        // The browser side keeps a target and its texture under the same number.
        Texture(t.0)
    }
    fn frame_values(&mut self, data: &[f32]) {
        unsafe { frame_values(data.as_ptr(), data.len()) }
    }
    fn draw_values(&mut self, d: [f32; 4]) {
        unsafe { draw_values(d[0], d[1], d[2], d[3]) }
    }
    fn bind(&mut self, slot: u32, t: Texture) {
        unsafe { bind(slot, t.0) }
    }
    fn begin(&mut self, t: Target, w: u32, h: u32, clear: bool) {
        unsafe { begin(t.0, w, h, clear as u32) }
    }
    fn draw(&mut self, p: Program, m: Mesh, instances: u32, mode: Mode) {
        unsafe { draw(p.0, m.0, instances, mode as u32) }
    }
    fn resolve(&mut self, from: Target, to: Target, w: u32, h: u32) {
        unsafe { resolve(from.0, to.0, w, h) }
    }
    fn blur_chain(&mut self, t: Target) {
        unsafe { blur_chain(t.0) }
    }
}
