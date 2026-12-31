#![cfg(target_os = "linux")]

use std::time::Instant;

use glam::{DQuat, DVec3};
use render::{Camera, PictureRenderer};
use world::{Appearance, Entity};

#[test]
fn a_heavier_scene_takes_the_graphics_chip_longer() {
    let wall = |metres_away| Entity {
        id: "k3v9x2m7q4t8w1zc".into(),
        name: "wall".into(),
        appearance: Appearance::Box {
            size: DVec3::new(10_000.0, 10_000.0, 0.5),
            srgb_color: [255; 3],
        },
        position: DVec3::new(0.0, -5000.0, -f64::from(metres_away)),
        rotation: DQuat::IDENTITY,
    };
    let farthest_first: Vec<Entity> = (1..=300).rev().map(wall).collect();
    let camera = Camera::looking_at(DVec3::ZERO, DVec3::NEG_Z).unwrap();
    let mut renderer = PictureRenderer::new(320, 180).unwrap();
    let mut fastest_times = |entities: &[Entity]| {
        let (mut processor_times, mut graphics_times) = (vec![], vec![]);
        for _ in 0..10 {
            let start = Instant::now();
            let times = renderer.draw(entities, &camera).unwrap();
            processor_times.push(start.elapsed() - times.waited);
            let graphics = times.graphics.unwrap();
            assert!(graphics <= times.submit_to_finished);
            graphics_times.push(graphics);
        }
        [processor_times, graphics_times].map(|times| times.into_iter().min().unwrap())
    };
    let [_, empty] = fastest_times(&[]);
    let [processor, heavy] = fastest_times(&farthest_first);
    let [_, empty_again] = fastest_times(&[]);
    renderer.close(Ok(())).unwrap();
    assert!(
        heavy > 3 * empty && heavy > 3 * empty_again,
        "300 walls took {heavy:?}, and nothing took {empty:?}, then {empty_again:?}"
    );
    assert!(
        processor < heavy,
        "the processor took {processor:?} without the wait, and the graphics chip {heavy:?}"
    );
}
