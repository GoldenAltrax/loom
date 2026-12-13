//! Silk and city effects, and the small set of functions the page can call.

pub mod city;
pub mod scene;

#[cfg(target_arch = "wasm32")]
mod exports {
    use crate::{city::MAX_DAYS, scene::Scene};
    use loom::webgl::WebGl;
    use std::cell::RefCell;

    thread_local! {
        static SCENE: RefCell<Option<Scene<WebGl>>> = const { RefCell::new(None) };
        static DAYS: RefCell<[[f32; 2]; MAX_DAYS]> = const { RefCell::new([[0.0; 2]; MAX_DAYS]) };
    }

    fn with<T: Default>(run: impl FnOnce(&mut Scene<WebGl>) -> T) -> T {
        SCENE.with_borrow_mut(|s| s.as_mut().map(run).unwrap_or_default())
    }

    #[no_mangle]
    pub extern "C" fn boot(lite: u32) {
        let scene = Scene::new(WebGl, lite != 0);
        SCENE.with_borrow_mut(|s| *s = Some(scene));
    }
    #[no_mangle]
    pub extern "C" fn size(width: u32, height: u32) {
        with(|s| s.set_size(width, height))
    }
    #[no_mangle]
    pub extern "C" fn point(x: f32, y: f32) {
        with(|s| s.point(x, y))
    }
    #[no_mangle]
    pub extern "C" fn pose(tilt: f32, rise: f32, light: f32, shade: f32) {
        with(|s| s.pose(tilt, rise, light, shade))
    }
    #[no_mangle]
    pub extern "C" fn travel(x: f32) {
        with(|s| s.travel(x))
    }
    #[no_mangle]
    pub extern "C" fn gather(x: f32, y: f32, half_width: f32, amount: f32) {
        with(|s| s.gather(x, y, half_width, amount))
    }
    #[no_mangle]
    pub extern "C" fn still(on: u32) {
        with(|s| s.set_still(on != 0))
    }
    #[no_mangle]
    pub extern "C" fn rest(on: u32) {
        with(|s| s.set_resting(on != 0))
    }
    #[no_mangle]
    pub extern "C" fn tone(r: f32, g: f32, b: f32) {
        with(|s| s.settings.tone = [r, g, b])
    }
    /// Numbers match SETTINGS in example/loom.js.
    #[no_mangle]
    pub extern "C" fn setting(which: u32, value: f32) {
        with(|s| match which {
            0 => s.settings.reflections = value > 0.5,
            1 => s.settings.threads = value > 0.5,
            2 => s.settings.horizon = value > 0.5,
            3 => s.settings.glow = value > 0.5,
            4 => s.set_swell(value),
            5 => s.settings.speed = value.clamp(0.0, 4.0),
            6 => s.settings.brightness = value.clamp(0.0, 3.0),
            _ => {}
        })
    }
    /// The page writes level and count pairs here, then calls `set_days`.
    #[no_mangle]
    pub extern "C" fn days_buffer() -> *mut f32 {
        DAYS.with_borrow_mut(|d| d.as_mut_ptr().cast())
    }
    #[no_mangle]
    pub extern "C" fn days_limit() -> u32 {
        MAX_DAYS as u32
    }
    #[no_mangle]
    pub extern "C" fn set_days(count: u32, first_weekday: u32) {
        DAYS.with_borrow(|d| {
            let n = (count as usize).min(MAX_DAYS);
            with(|s| s.set_days(&d[..n], first_weekday as usize % 7))
        })
    }
    #[no_mangle]
    pub extern "C" fn frame(dt: f32) -> u32 {
        with(|s| s.frame(dt) as u32)
    }
    #[no_mangle]
    pub extern "C" fn scale() -> f32 {
        with(|s| s.governor.scale)
    }
    #[no_mangle]
    pub extern "C" fn fps() -> f32 {
        with(|s| s.governor.fps)
    }
    #[no_mangle]
    pub extern "C" fn pick(x: f32, y: f32) -> i32 {
        with(|s| s.pick(x, y).map_or(-1, |i| i as i32))
    }
    #[no_mangle]
    pub extern "C" fn highlight(day: i32) {
        with(|s| s.highlighted = usize::try_from(day).ok())
    }
    #[no_mangle]
    pub extern "C" fn best_day() -> i32 {
        with(|s| s.city().best.map_or(-1, |i| i as i32))
    }
    #[no_mangle]
    pub extern "C" fn day_x(day: u32) -> f32 {
        with(|s| s.city().days.get(day as usize).map_or(0.0, |d| d.x))
    }
}
