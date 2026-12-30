use glam::{DQuat, DVec3};
use render::{BenchRenderer, Camera};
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
    let mut renderer = BenchRenderer::new(320, 180).unwrap();
    let mut fastest_graphics_time = |entities: &[Entity]| {
        (0..10)
            .map(|_| {
                let times = renderer.draw(entities, &camera).unwrap();
                let graphics = times.graphics.unwrap();
                assert!(graphics <= times.submit_to_finished);
                graphics
            })
            .min()
            .unwrap()
    };
    let empty = fastest_graphics_time(&[]);
    let heavy = fastest_graphics_time(&farthest_first);
    let empty_again = fastest_graphics_time(&[]);
    renderer.close(Ok(())).unwrap();
    assert!(
        heavy > 3 * empty && heavy > 3 * empty_again,
        "300 walls took {heavy:?}, and nothing took {empty:?}, then {empty_again:?}"
    );
}
