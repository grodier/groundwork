use std::time::Duration;

use glam::{DQuat, DVec3, dvec3};
use tools::StressTestShapes;
use world::{Appearance, Entity, Viewpoint};

fn ground() -> Entity {
    Entity {
        id: "k3v9x2m7q4t8w1zc".into(),
        name: "ground".into(),
        appearance: Appearance::Box {
            size: dvec3(30.0, 1.0, 30.0),
            srgb_color: [90, 143, 78],
        },
        position: DVec3::NEG_Y,
        rotation: DQuat::IDENTITY,
    }
}

fn front() -> Viewpoint {
    Viewpoint {
        name: "front".into(),
        position: dvec3(3.0, 4.0, 11.0),
        look_at: DVec3::Y,
    }
}

#[test]
fn every_shape_is_a_separate_box_one_metre_wide_after_the_scenes_own() {
    let mut entities = vec![ground()];
    StressTestShapes::add_to(&mut entities, 100, &front(), 1.0);
    assert_eq!(entities.len(), 101);
    assert_eq!(entities[0], ground());
    for (index, shape) in entities.iter().enumerate().skip(1) {
        let Appearance::Box { size, .. } = shape.appearance else {
            panic!("{shape:?}");
        };
        assert_eq!(size, DVec3::ONE);
        for other in &entities[..index] {
            assert_ne!(shape.id, other.id);
            assert_ne!(shape.position, other.position);
        }
    }
}

#[test]
fn every_shape_bobs_and_turns_by_itself() {
    let mut entities = vec![ground()];
    let shapes = StressTestShapes::add_to(&mut entities, 100, &front(), 1.0);
    let mut places_at = |milliseconds| {
        shapes.move_to(Duration::from_millis(milliseconds), &mut entities);
        assert_eq!(entities[0], ground());
        entities[1..]
            .iter()
            .map(|shape| (shape.position, shape.rotation))
            .collect::<Vec<_>>()
    };
    let start = places_at(0);
    let later = places_at(100);
    let mut climbs = vec![];
    for (&(old_position, old_rotation), &(position, rotation)) in start.iter().zip(&later) {
        let moved = position - old_position;
        assert!(moved.y != 0.0 && moved.x == 0.0 && moved.z == 0.0);
        assert!(rotation.angle_between(old_rotation) > 0.01);
        assert!(!climbs.contains(&moved.y));
        climbs.push(moved.y);
    }
    assert_eq!(places_at(0), start);
}
