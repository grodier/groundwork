use std::{f64::consts::TAU, time::Duration};

use glam::{DQuat, DVec3};
use world::{Appearance, Entity, Viewpoint};

const SIDE_METRES: f64 = 1.0;
const BOB_METRES: f64 = 0.5;
/// No corner gets this far from the middle of its shape's path, as the farthest is
/// √(0.5² + 0.5² + 1²) metres away.
const REACH_METRES: f64 = 1.25;
const NEAREST_SHAPE_METRES: f64 = 10.0;
const NARROWEST_PICTURE: f64 = 4.0 / 3.0;

/// Boxes that bob and turn, added to a scene to make it harder to draw.
pub struct AddedShapes {
    motions: Vec<Motion>,
}

struct Motion {
    centre: DVec3,
    starting_angle: f64,
    radians_per_second: f64,
}

impl AddedShapes {
    /// Puts the shapes at the end of `entities`. The same arguments always give the same shapes. All
    /// stay in view from the viewpoint if the picture is 4:3 or wider. No scene says where its
    /// ground is, so they stay above the viewpoint or what it looks at, whichever is lower, unless
    /// that leaves no room in view.
    pub fn add_to(
        entities: &mut Vec<Entity>,
        count: u32,
        viewpoint: &Viewpoint,
        vertical_field_of_view_radians: f64,
    ) -> Self {
        let cloud = Cloud::new(count, viewpoint, vertical_field_of_view_radians);
        let motions = (1..=count)
            .map(|number| {
                // Some sets of primes nearly line up again after a while. With 2, 3 and 5, thousands
                // of 10,000 shapes would overlap.
                let scattered = |prime: f64| (f64::from(number) * prime.sqrt()).fract();
                let color_part = |prime| (80.0 + 175.0 * scattered(prime)) as u8;
                entities.push(Entity {
                    id: format!("{number:016}"),
                    name: format!("added shape {number}"),
                    appearance: Appearance::Box {
                        size: DVec3::splat(SIDE_METRES),
                        srgb_color: [11.0, 13.0, 17.0].map(color_part),
                    },
                    position: DVec3::ZERO,
                    rotation: DQuat::IDENTITY,
                });
                Motion {
                    centre: cloud.point([2.0, 3.0, 23.0].map(scattered)),
                    starting_angle: scattered(5.0) * TAU,
                    radians_per_second: 0.5 + 1.5 * scattered(19.0),
                }
            })
            .collect();
        let shapes = Self { motions };
        shapes.move_to(Duration::ZERO, entities);
        shapes
    }

    /// Takes the list they were added to, with the shapes still at its end.
    pub fn move_to(&self, time_since_added: Duration, entities: &mut [Entity]) {
        let first = entities.len() - self.motions.len();
        for (entity, motion) in entities[first..].iter_mut().zip(&self.motions) {
            let angle =
                motion.starting_angle + motion.radians_per_second * time_since_added.as_secs_f64();
            let height = BOB_METRES * angle.sin() - SIDE_METRES / 2.0;
            entity.position = motion.centre + DVec3::Y * height;
            entity.rotation = DQuat::from_rotation_y(angle);
        }
    }
}

/// The part of the view where a shape's path can be centred: a pyramid with its tip near the
/// viewpoint, minus what's below the ground.
struct Cloud {
    tip: DVec3,
    forward: DVec3,
    to_right_edge: DVec3,
    to_top_edge: DVec3,
    lowest_height: f64,
    nearest: f64,
    farthest: f64,
}

impl Cloud {
    fn new(count: u32, viewpoint: &Viewpoint, vertical_field_of_view_radians: f64) -> Self {
        let Viewpoint {
            position, look_at, ..
        } = *viewpoint;
        let forward = (look_at - position).normalize_or(DVec3::NEG_Z);
        let right = forward.cross(DVec3::Y).normalize_or(DVec3::X);
        let half_height = (vertical_field_of_view_radians / 2.0).tan();
        let to_top_edge = right.cross(forward) * half_height;

        // Moving the pyramid in by this much leaves room for a shape on every side.
        let tip = position + forward * REACH_METRES / (vertical_field_of_view_radians / 2.0).sin();
        let lowest_height = position.y.min(look_at.y) + REACH_METRES;
        let mut nearest = NEAREST_SHAPE_METRES;
        let mut farthest = NEAREST_SHAPE_METRES + 7.0 * f64::from(count).cbrt();
        let climb_along_top_edge = forward.y + to_top_edge.y;
        let view_ends_at_ground = (lowest_height - tip.y) / climb_along_top_edge;
        if climb_along_top_edge < 0.0 && view_ends_at_ground > 0.0 {
            farthest = farthest.min(view_ends_at_ground);
            nearest = nearest.min(farthest / 2.0);
        }
        Self {
            tip,
            forward,
            to_right_edge: right * half_height * NARROWEST_PICTURE,
            to_top_edge,
            lowest_height,
            nearest,
            farthest,
        }
    }

    fn point(&self, [across, up, along]: [f64; 3]) -> DVec3 {
        let between = |from: f64, to: f64, part: f64| from + (to - from) * part;
        let distance = between(self.nearest.powi(3), self.farthest.powi(3), along).cbrt();
        let middle = self.tip + self.forward * distance;
        let ground_in_view = (self.lowest_height - middle.y) / (self.to_top_edge.y * distance);
        let has_room_above_ground = ground_in_view < 1.0;
        let bottom = if has_room_above_ground {
            ground_in_view.max(-1.0)
        } else {
            -1.0
        };
        middle
            + distance
                * (self.to_right_edge * between(-1.0, 1.0, across)
                    + self.to_top_edge * between(bottom, 1.0, up))
    }
}
