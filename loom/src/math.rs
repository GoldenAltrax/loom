//! Just enough vector maths for a camera and a scene.

pub type Vec3 = [f32; 3];
/// Column-major, the layout GPUs expect.
pub type Mat4 = [f32; 16];

pub fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `a + b * s`
pub fn add_scaled(a: Vec3, b: Vec3, s: f32) -> Vec3 {
    [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn fract(x: f32) -> f32 {
    x - x.floor()
}

/// Repeatable noise in 0..1 from a position, so a layout looks the same every visit.
pub fn hash(x: f32, y: f32) -> f32 {
    fract((x * 12.9 + y * 78.2).sin() * 437.5)
}
