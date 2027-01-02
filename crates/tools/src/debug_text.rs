use std::{
    cmp::Ordering,
    f64::consts::FRAC_PI_4,
    time::{Duration, Instant},
};

use glam::DVec3;

use crate::format_time;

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

#[derive(Default)]
pub struct DebugText {
    recent_frames: Vec<FrameTime>,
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
        self.recent_frames.push(FrameTime {
            finished,
            processor,
            graphics,
        });
    }

    /// Changes only four times a second, so that you can read it.
    pub fn text(
        &mut self,
        now: Instant,
        position: DVec3,
        radians_left_of_north: f64,
        radians_above_horizon: f64,
    ) -> &str {
        if self
            .text_changed
            .is_some_and(|text_changed| now - text_changed < BETWEEN_CHANGES)
        {
            return &self.text;
        }
        self.text_changed = Some(now);

        let frames = &mut self.recent_frames;
        frames.retain(|frame| now - frame.finished < Duration::from_secs(1));
        self.text = format!(
            "{fps} FPS
              now   slowest in last second
Processor {processor}
Graphics  {graphics}

Position   {position}
Facing     {facing}",
            fps = frames.len(),
            processor = format_latest_and_slowest(frames.iter().map(|frame| frame.processor)),
            graphics = format_latest_and_slowest(frames.iter().filter_map(|frame| frame.graphics)),
            position = format_position(position),
            facing = format_facing(radians_left_of_north, radians_above_horizon),
        );
        &self.text
    }
}

fn format_latest_and_slowest(times: impl DoubleEndedIterator<Item = Duration> + Clone) -> String {
    format!(
        "{:>7} {:>8}",
        format_time(times.clone().next_back()),
        format_time(times.max())
    )
}

fn format_position(position: DVec3) -> String {
    let [x, y, z] = position.to_array().map(|metres| metres.round() as i64);
    format!("{x}, {y}, {z}")
}

fn format_facing(radians_left_of_north: f64, radians_above_horizon: f64) -> String {
    let eighths_left = (radians_left_of_north / FRAC_PI_4).round() as i64;
    let direction = DIRECTIONS_TURNING_LEFT[eighths_left.rem_euclid(8) as usize];
    let degrees_up = radians_above_horizon.to_degrees().round() as i64;
    let tilt = match degrees_up.cmp(&0) {
        Ordering::Greater => format!("{degrees_up}° up"),
        Ordering::Less => format!("{}° down", -degrees_up),
        Ordering::Equal => "level".to_owned(),
    };
    format!("{direction}, {tilt}")
}
