//! The drawing layer, as effects see it. One implementation exists today
//! ([`crate::webgl`]); another can be added without changing any effect's logic.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Program(pub u32);
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mesh(pub u32);
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Texture(pub u32);
/// Something to draw into. Number 0 is the screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Target(pub u32);
impl Target {
    pub const SCREEN: Target = Target(0);
}

#[derive(Clone, Copy)]
pub enum Format {
    /// One half-float channel.
    R16 = 0,
    /// Four half-float channels.
    Rgba16 = 1,
}

/// One shader input: where it goes and how many floats it has.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Attribute {
    pub slot: u32,
    pub floats: u32,
    pub per_instance: u32,
}

pub struct MeshDesc<'a> {
    pub attributes: &'a [Attribute],
    pub vertices: &'a [f32],
    pub instances: &'a [f32],
    pub indices: &'a [u32],
    pub strip: bool,
}

#[derive(Clone, Copy)]
pub struct TargetDesc {
    pub width: u32,
    pub height: u32,
    /// 0 for a plain texture, more for smooth edges (needs [`Gpu::resolve`] to read back).
    pub samples: u32,
    pub depth: bool,
    /// Keep smaller blurred copies, filled by [`Gpu::blur_chain`].
    pub mips: bool,
    /// Half the memory: 10 bits a channel, 0 to 1 only. Store square roots to keep dark tones smooth.
    pub packed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Nearest surface wins.
    Solid = 0,
    /// Behind everything already drawn.
    Backdrop = 1,
    /// Adds light, hidden by what is in front.
    Light = 2,
    /// Covers the whole target.
    Cover = 3,
    /// Covers the whole target, adding to it.
    CoverAdd = 4,
}

pub trait Gpu {
    /// `shared` goes in front of both shaders.
    fn program(&mut self, shared: &str, vertex: &str, fragment: &str) -> Program;
    /// Shaders compile in the background; nothing should be drawn until this is true.
    fn ready(&mut self) -> bool;
    fn mesh(&mut self, desc: &MeshDesc) -> Mesh;
    fn set_instances(&mut self, mesh: Mesh, instances: &[f32]);
    fn texture(&mut self, width: u32, height: u32, format: Format) -> Texture;
    fn upload(&mut self, texture: Texture, data: &[f32]);
    fn target(&mut self, desc: TargetDesc) -> Target;
    fn free_target(&mut self, target: Target);
    fn target_texture(&self, target: Target) -> Texture;
    /// Values every shader can read, and the few that change per draw.
    fn frame_values(&mut self, data: &[f32]);
    fn draw_values(&mut self, data: [f32; 4]);
    fn bind(&mut self, slot: u32, texture: Texture);
    fn begin(&mut self, target: Target, width: u32, height: u32, clear: bool);
    fn draw(&mut self, program: Program, mesh: Mesh, instances: u32, mode: Mode);
    fn resolve(&mut self, from: Target, to: Target, width: u32, height: u32);
    fn blur_chain(&mut self, target: Target);
}
