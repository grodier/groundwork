use std::{f64::consts::SQRT_2, time::Duration};

use glam::{DQuat, DVec3, Vec3Swizzles, dvec3};
use render::{Camera, VERTICAL_FIELD_OF_VIEW_RADIANS, draw_picture};
use tools::AddedShapes;
use world::{Entity, Viewpoint};

fn add_shapes(count: u32, position: DVec3, look_at: DVec3) -> (Vec<Entity>, AddedShapes) {
    let viewpoint = Viewpoint {
        name: "front".into(),
        position,
        look_at,
    };
    let mut entities = vec![];
    let shapes = AddedShapes::add_to(
        &mut entities,
        count,
        &viewpoint,
        VERTICAL_FIELD_OF_VIEW_RADIANS.into(),
    );
    (entities, shapes)
}

fn corners(shape: &Entity) -> impl Iterator<Item = DVec3> {
    [-0.5, 0.5].into_iter().flat_map(move |x| {
        [0.0, 1.0].into_iter().flat_map(move |y| {
            [-0.5, 0.5]
                .into_iter()
                .map(move |z| shape.position + shape.rotation * dvec3(x, y, z))
        })
    })
}

#[test]
fn every_shape_stays_in_view_and_above_ground_from_any_viewpoint_with_room() {
    let half_height = f64::from(VERTICAL_FIELD_OF_VIEW_RADIANS / 2.0).tan();
    let half_width = half_height * 4.0 / 3.0;
    for (position, look_at, has_room_above_ground) in [
        (dvec3(3.0, 4.0, 11.0), dvec3(0.0, 1.0, 0.0), true),
        (dvec3(0.0, 2.0, 10.0), dvec3(0.0, 1.0, 0.0), true),
        (dvec3(0.0, 16.0, 0.0), DVec3::ZERO, true),
        (dvec3(0.0, 9.0, 9.0), DVec3::ZERO, true),
        (dvec3(0.0, 0.0, 0.0), dvec3(0.0, 90.0, 0.0), true),
        (dvec3(10_001.7, 501.6, 4.9), dvec3(9999.9, 500.6, 0.0), true),
        (dvec3(5.0, -40.0, 0.0), dvec3(-900.0, 80.0, 40.0), true),
        (dvec3(0.0, 2.0, 0.0), DVec3::ZERO, false),
        (dvec3(0.0, 2.0, 2.0), DVec3::ZERO, false),
    ] {
        let camera = Camera::looking_at(position, look_at).unwrap();
        for count in [1, 1000] {
            let (mut entities, shapes) = add_shapes(count, position, look_at);
            for seconds in 0..20 {
                shapes.move_to(Duration::from_secs(seconds), &mut entities);
                for corner in entities.iter().flat_map(corners) {
                    let seen = camera.rotation().inverse() * (corner - position);
                    let ahead = -seen.z;
                    assert!(
                        seen.x.abs() <= half_width * ahead && seen.y.abs() <= half_height * ahead,
                        "{corner} isn't in view from {position} to {look_at}"
                    );
                    assert!(
                        !has_room_above_ground || corner.y >= position.y.min(look_at.y),
                        "{corner} is underground, seen from {position} to {look_at}"
                    );
                }
            }
        }
    }
}

/// Shapes that overlap hide each other, which makes them easier to draw. Turned boxes can touch at
/// their corners until their middles are √2 metres apart.
#[test]
fn no_two_of_10_000_shapes_overlap_as_they_move() {
    let (mut entities, shapes) = add_shapes(10_000, dvec3(3.0, 4.0, 11.0), DVec3::Y);
    for seconds in 0..10 {
        shapes.move_to(Duration::from_secs(seconds), &mut entities);
        let mut positions: Vec<DVec3> = entities.iter().map(|shape| shape.position).collect();
        positions.sort_by(|a, b| a.x.total_cmp(&b.x));
        for (index, a) in positions.iter().enumerate() {
            for b in positions[index + 1..]
                .iter()
                .take_while(|b| b.x - a.x < SQRT_2)
            {
                let apart = b - a;
                assert!(
                    apart.xz().length() >= SQRT_2 || apart.y.abs() >= 1.0,
                    "{a} and {b} overlap after {seconds} seconds"
                );
            }
        }
    }
}

mod needs_vulkan {
    use super::*;

    #[test]
    fn moving_one_of_10_000_shapes_changes_only_that_one() {
        const SKY: [u8; 4] = [135, 206, 235, 255];
        let (position, look_at) = (dvec3(3.0, 4.0, 11.0), DVec3::Y);
        let camera = Camera::looking_at(position, look_at).unwrap();
        let draw = |entities: &[Entity]| {
            let picture = draw_picture(entities, &camera, 640, 360).unwrap();
            picture.rgba_pixels.as_chunks::<4>().0.to_vec()
        };

        let (mut entities, _) = add_shapes(10_000, position, look_at);
        let distance = |index: &usize| entities[*index].position.distance(position);
        let nearest = (0..entities.len())
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .unwrap();
        let before = draw(&entities);
        let alone_before = draw(&entities[nearest..=nearest]);
        entities[nearest].position += dvec3(-0.7, 0.4, 0.2);
        entities[nearest].rotation *= DQuat::from_rotation_y(0.5);
        let after = draw(&entities);
        let alone_after = draw(&entities[nearest..=nearest]);

        let mut changed_count = 0;
        for index in 0..before.len() {
            if before[index] != after[index] {
                changed_count += 1;
                assert!(
                    alone_before[index] != SKY || alone_after[index] != SKY,
                    "pixel {index} changed, though the shape was never there"
                );
            }
        }
        assert!(changed_count > 0);
    }
}
