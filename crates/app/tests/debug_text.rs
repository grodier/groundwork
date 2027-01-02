use std::time::Instant;

use app::text_from_camera;
use glam::dvec3;
use render::Camera;
use tools::DebugText;

#[test]
fn says_where_the_camera_is_and_faces() {
    let position = dvec3(10.0, 20.0, 30.0);
    let east_and_60_degrees_down = dvec3(1.0, -f64::sqrt(3.0), 0.0);
    let camera = Camera::looking_at(position, position + east_and_60_degrees_down).unwrap();
    let mut debug_text = DebugText::default();
    let text = text_from_camera(&mut debug_text, Instant::now(), &camera);
    assert!(
        text.ends_with("\n\nPosition   10, 20, 30\nFacing     east, 60° down"),
        "{text}"
    );
}
