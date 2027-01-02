use std::{
    cmp::Ordering,
    collections::VecDeque,
    f64::consts::FRAC_PI_4,
    time::{Duration, Instant},
};

use glam::DVec3;

use crate::format_time;

const ONE_SECOND: Duration = Duration::from_secs(1);
const BETWEEN_CHANGES: Duration = Duration::from_millis(250);
const DIRECTIONS_TURNING_LEFT: [&str; 8] = [
    "north",
    "north-west",
    "west",
    "south-west",
    "south",
    "south-east",
    "east",
    "north-east",
];

struct FrameTime {
    finished: Instant,
    processor: Duration,
    graphics: Option<Duration>,
}

/// What the window's debug box says: how fast frames are drawn, where you are and which way you
/// face.
#[derive(Default)]
pub struct DebugText {
    last_second: VecDeque<FrameTime>,
    first_finished_since_gap: Option<Instant>,
    text: String,
    text_changed: Option<Instant>,
}

impl DebugText {
    pub fn add_frame(
        &mut self,
        finished: Instant,
        processor: Duration,
        graphics: Option<Duration>,
    ) {
        self.first_finished_since_gap.get_or_insert(finished);
        self.last_second.push_back(FrameTime {
            finished,
            processor,
            graphics,
        });
    }

    /// Takes the yaw in radians left of -Z, which is north, and the pitch in radians above the
    /// horizon.
    ///
    /// A time is "n/a" if the last second has none. So is the FPS until frames have been drawn for a
    /// whole second, because counting part of one would read too low. Changes four times a second,
    /// so that you can read it.
    pub fn text(&mut self, now: Instant, position: DVec3, yaw: f64, pitch: f64) -> &str {
        while self
            .last_second
            .pop_front_if(|frame| now - frame.finished >= ONE_SECOND)
            .is_some()
        {}
        if self.last_second.is_empty() {
            self.first_finished_since_gap = None;
        }
        if self
            .text_changed
            .is_none_or(|text_changed| now - text_changed >= BETWEEN_CHANGES)
        {
            self.text = [
                self.format_fps(now),
                "              now   slowest in last second".to_owned(),
                format_times(
                    "Processor",
                    self.last_second.iter().map(|frame| frame.processor),
                ),
                format_times(
                    "Graphics",
                    self.last_second.iter().filter_map(|frame| frame.graphics),
                ),
                String::new(),
                format_position(position),
                format_facing(yaw, pitch),
            ]
            .join("\n");
            // With no times to show, the next frame's shouldn't wait for a quarter of a second.
            self.text_changed = self.last_second.back().map(|_| now);
        }
        &self.text
    }

    fn format_fps(&self, now: Instant) -> String {
        match self.first_finished_since_gap {
            Some(first) if now - first >= ONE_SECOND => format!("{} FPS", self.last_second.len()),
            _ => "n/a FPS".to_owned(),
        }
    }
}

fn format_times(name: &str, times: impl DoubleEndedIterator<Item = Duration> + Clone) -> String {
    format!(
        "{name:<9} {:>7} {:>8}",
        format_time(times.clone().next_back()),
        format_time(times.max())
    )
}

fn format_position(position: DVec3) -> String {
    let [x, y, z] = position.to_array().map(|metres| metres.round() as i64);
    format!("Position   {x}, {y}, {z}")
}

fn format_facing(yaw: f64, pitch: f64) -> String {
    let eighths_left = (yaw / FRAC_PI_4).round() as i64;
    let direction = DIRECTIONS_TURNING_LEFT[eighths_left.rem_euclid(8) as usize];
    let degrees_up = pitch.to_degrees().round() as i64;
    let tilt = match degrees_up.cmp(&0) {
        Ordering::Greater => format!("{degrees_up}° up"),
        Ordering::Less => format!("{}° down", -degrees_up),
        Ordering::Equal => "level".to_owned(),
    };
    format!("Facing     {direction}, {tilt}")
}
