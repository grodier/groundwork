use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use glam::{DQuat, DVec3, dvec3};
use render::{Camera, draw_picture};
use world::{Appearance, Entity};

fn box_centred_at(centre: DVec3, rotation: DQuat, size: DVec3, srgb_color: [u8; 3]) -> Entity {
    Entity {
        id: "k3v9x2m7q4t8w1zc".into(),
        name: "box".into(),
        appearance: Appearance::Box { size, srgb_color },
        position: centre - rotation * DVec3::Y * size.y / 2.0,
        rotation,
    }
}

#[track_caller]
fn assert_pixel(entities: &[Entity], camera: &Camera, rgb: [u8; 3]) {
    const DRIVER_ROUNDING_ERROR: u8 = 1;
    let pixel = draw_picture(entities, camera, 1, 1).unwrap().rgba_pixels;
    let is_close = rgb
        .iter()
        .zip(&pixel)
        .all(|(a, b)| a.abs_diff(*b) <= DRIVER_ROUNDING_ERROR);
    assert!(is_close, "{pixel:?} isn't {rgb:?} from {}", camera.position);
}

#[test]
fn every_pixel_of_an_empty_scene_is_sky() {
    let camera = Camera {
        position: DVec3::Z,
        look_at: DVec3::ZERO,
    };
    let picture = draw_picture(&[], &camera, 64, 36).unwrap();
    assert_eq!(picture.rgba_pixels.len(), 64 * 36 * 4);
    for pixel in picture.rgba_pixels.as_chunks().0 {
        assert_eq!(pixel, &[135, 206, 235, 255]);
    }
}

/// Light is 0.3 + 0.7 × the cosine of the angle to the sun, or 0.3 for a side facing away from it.
/// The sun is towards (3, 6, 2) / 7, so up gets 0.9, +X 0.6, +Z 0.5, halfway between +X and +Z
/// 0.65, and down 0.3. In sRGB, those are 243, 203, 188, 211 and 149.
#[test]
fn the_sun_lights_a_side_by_the_way_it_faces() {
    let cube = DVec3::splat(2.0);
    let stretched = dvec3(1.0, 5.0, 3.0);
    let on_its_side = DQuat::from_rotation_z(FRAC_PI_2);
    let turned = DQuat::from_rotation_y(FRAC_PI_4);
    for (rotation, size, facing, light) in [
        (DQuat::IDENTITY, cube, DVec3::Y, 243),
        (DQuat::IDENTITY, cube, DVec3::X, 203),
        (DQuat::IDENTITY, cube, DVec3::Z, 188),
        (DQuat::IDENTITY, cube, DVec3::NEG_Y, 149),
        (on_its_side, stretched, DVec3::Y, 243),
        (on_its_side, stretched, DVec3::X, 203),
        (on_its_side, stretched, DVec3::Z, 188),
        (turned, stretched, dvec3(1.0, 0.0, 1.0), 211),
    ] {
        let entity = box_centred_at(DVec3::ZERO, rotation, size, [255; 3]);
        let camera = Camera {
            position: facing * 10.0,
            look_at: DVec3::ZERO,
        };
        assert_pixel(&[entity], &camera, [light; 3]);
    }
}

#[test]
fn the_nearest_box_shows_from_10_cm_to_10_km() {
    let (red, blue) = ([188, 0, 0], [0, 0, 188]);
    let far_from_the_centre = DVec3::splat(10_000_000.0);
    for position in [DVec3::ZERO, far_from_the_centre] {
        let box_ahead = |distance, side, srgb_color| {
            let centre = position + DVec3::NEG_Z * (distance + side / 2.0);
            box_centred_at(centre, DQuat::IDENTITY, DVec3::splat(side), srgb_color)
        };
        let near = box_ahead(0.1, 0.02, [255, 0, 0]);
        let far = box_ahead(10_000.0, 1000.0, [0, 0, 255]);
        let camera = Camera {
            position,
            look_at: position + DVec3::NEG_Z,
        };
        let mut entities = vec![far];
        assert_pixel(&entities, &camera, blue);
        entities.push(near);
        assert_pixel(&entities, &camera, red);
        entities.reverse();
        assert_pixel(&entities, &camera, red);
    }
}

#[test]
fn tilting_from_minus_z_to_straight_up_or_down_keeps_the_picture_upright() {
    for (straight, row_towards_minus_z) in [(DVec3::Y, 1), (DVec3::NEG_Y, 0)] {
        let centre = straight * 10.0 + DVec3::NEG_Z * 3.0;
        let entity = box_centred_at(centre, DQuat::IDENTITY, DVec3::splat(2.0), [255; 3]);
        let camera = Camera {
            position: DVec3::ZERO,
            look_at: straight,
        };
        let pixels = draw_picture(&[entity], &camera, 1, 2).unwrap().rgba_pixels;
        let is_sky = |row: usize| pixels[row * 4..][..3] == [135, 206, 235];
        assert!(!is_sky(row_towards_minus_z), "{straight}");
        assert!(is_sky(1 - row_towards_minus_z), "{straight}");
    }
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "rotation: DQuat(0.0, 0.0, 0.0, 2.0)")]
fn a_rotation_whose_length_is_not_1_stops_a_debug_build() {
    let mut entity = box_centred_at(DVec3::ZERO, DQuat::IDENTITY, DVec3::ONE, [255; 3]);
    entity.rotation *= 2.0;
    let camera = Camera {
        position: DVec3::Z,
        look_at: DVec3::ZERO,
    };
    let _ = draw_picture(&[entity], &camera, 1, 1);
}

#[test]
fn a_camera_must_face_somewhere() {
    let camera = Camera {
        position: DVec3::ONE,
        look_at: DVec3::ONE,
    };
    let error = draw_picture(&[], &camera, 64, 36).err().unwrap();
    assert!(error.to_string().contains("faces no direction"), "{error}");
}

#[test]
fn rejects_a_size_the_driver_cannot_draw() {
    let camera = Camera {
        position: DVec3::Z,
        look_at: DVec3::ZERO,
    };
    for (width, height) in [(0, 36), (64, 0), (u32::MAX, 36)] {
        let Err(error) = draw_picture(&[], &camera, width, height) else {
            panic!("drew {width}x{height}");
        };
        assert!(
            error
                .to_string()
                .starts_with(&format!("A picture can't be {width}x{height}.")),
            "{error}"
        );
    }
}
