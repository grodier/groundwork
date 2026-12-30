use std::{
    f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2},
    time::Duration,
};

use app::{Keys, fly, turn};
use glam::{DVec3, dvec3};
use render::Camera;

fn camera_facing(direction: DVec3) -> Camera {
    Camera::looking_at(DVec3::ZERO, direction).unwrap()
}

#[track_caller]
fn assert_flies(direction: DVec3, keys: Keys, metres_in_one_second: DVec3) {
    let mut camera = camera_facing(direction);
    fly(&mut camera, &keys, Duration::from_secs(1));
    assert_close(camera.position, metres_in_one_second);
}

#[track_caller]
fn assert_close(position: DVec3, wanted: DVec3) {
    assert!(
        position.abs_diff_eq(wanted, 1e-9),
        "{position} isn't {wanted}"
    );
}

#[test]
fn you_fly_the_same_distance_at_any_frame_rate() {
    for (fast, metres) in [(false, 10.0), (true, 100.0)] {
        for frames_per_second in [1, 10, 50, 125, 1000] {
            let keys = Keys {
                forward: true,
                fast,
                ..Keys::default()
            };
            let mut camera = camera_facing(DVec3::X);
            for _ in 0..2 * frames_per_second {
                fly(
                    &mut camera,
                    &keys,
                    Duration::from_secs(1) / frames_per_second,
                );
            }
            assert_close(camera.position, dvec3(metres, 0.0, 0.0));
        }
    }
}

#[test]
fn w_goes_where_you_look_and_e_goes_straight_up() {
    let forward = || Keys {
        forward: true,
        ..Keys::default()
    };
    let up = || Keys {
        up: true,
        ..Keys::default()
    };
    // A 3-4-5 triangle.
    let ahead_and_down = dvec3(0.0, -3.0, -4.0);
    assert_flies(ahead_and_down, forward(), dvec3(0.0, -3.0, -4.0));
    assert_flies(ahead_and_down, up(), dvec3(0.0, 5.0, 0.0));
    assert_flies(DVec3::NEG_Y, forward(), dvec3(0.0, -5.0, 0.0));
    assert_flies(DVec3::NEG_Y, up(), dvec3(0.0, 5.0, 0.0));
}

#[test]
fn several_keys_at_once_never_go_faster_than_one() {
    let side = 5.0 * FRAC_1_SQRT_2;
    let forward_and_right = Keys {
        forward: true,
        right: true,
        ..Keys::default()
    };
    assert_flies(DVec3::NEG_Z, forward_and_right, dvec3(side, 0.0, -side));

    let forward_and_back = Keys {
        forward: true,
        back: true,
        ..Keys::default()
    };
    assert_flies(DVec3::NEG_Z, forward_and_back, DVec3::ZERO);

    let down_and_up = Keys {
        forward: true,
        up: true,
        ..Keys::default()
    };
    assert_flies(DVec3::NEG_Y, down_and_up, DVec3::ZERO);
}

#[test]
fn looking_stops_at_straight_up_and_down_without_turning_you_round() {
    let mut camera = camera_facing(DVec3::X);
    turn(&mut camera, 0.0, -5000.0);
    assert_eq!(camera.pitch, FRAC_PI_2);
    turn(&mut camera, 0.0, 5000.0);
    assert_eq!(camera.pitch, -FRAC_PI_2);
    turn(&mut camera, 0.0, -900.0);
    let keys = Keys {
        forward: true,
        ..Keys::default()
    };
    fly(&mut camera, &keys, Duration::from_secs(1));
    assert_close(camera.position, dvec3(5.0, 0.0, 0.0));
}
