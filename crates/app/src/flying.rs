use std::{f64::consts::FRAC_PI_2, time::Duration};

use glam::DVec3;
use render::Camera;

const METRES_PER_SECOND: f64 = 5.0;
const FAST_METRES_PER_SECOND: f64 = 50.0;
const DEGREES_PER_MOUSE_STEP: f64 = 0.1;

/// Which way the held keys ask to fly.
#[derive(Default)]
pub struct Keys {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub fast: bool,
}

/// Keys that pull against each other slow you down. Pulling the same way never adds speed.
pub fn fly(camera: &mut Camera, keys: &Keys, elapsed: Duration) {
    let axis = |towards: bool, away: bool| f64::from(towards) - f64::from(away);
    let where_you_look = camera.rotation()
        * DVec3::new(
            axis(keys.right, keys.left),
            0.0,
            axis(keys.back, keys.forward),
        );
    let direction = where_you_look + DVec3::Y * axis(keys.up, keys.down);
    let speed = if keys.fast {
        FAST_METRES_PER_SECOND
    } else {
        METRES_PER_SECOND
    };
    // Normalizing would turn the rounding left by opposite keys into full speed.
    camera.position += direction.clamp_length_max(1.0) * speed * elapsed.as_secs_f64();
}

/// Takes how far the mouse moved to the right and down. Stops at straight up and straight down.
pub fn turn(camera: &mut Camera, right: f32, down: f32) {
    let radians = |steps: f32| (f64::from(steps) * DEGREES_PER_MOUSE_STEP).to_radians();
    camera.yaw -= radians(right);
    camera.pitch = (camera.pitch - radians(down)).clamp(-FRAC_PI_2, FRAC_PI_2);
}
