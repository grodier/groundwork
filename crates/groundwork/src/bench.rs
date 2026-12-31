use std::{
    error::Error,
    time::{Duration, Instant},
};

use render::{Camera, PictureDrawTimes, PictureRenderer};
use tools::AddedShapes;
use world::Entity;

const WARM_UP_FRAMES: usize = 10;
const TIMED_FRAMES: usize = 300;
const BETWEEN_FRAMES: Duration = Duration::from_millis(16);

pub struct TimedFrame {
    processor: Duration,
    graphics: Option<Duration>,
    submit_to_finished: Duration,
}

pub fn draw_frames(
    entities: &mut [Entity],
    added_shapes: &AddedShapes,
    camera: &Camera,
    width: u32,
    height: u32,
) -> Result<(String, Vec<TimedFrame>), Box<dyn Error>> {
    let mut renderer = PictureRenderer::new(width, height)?;
    let driver = renderer.driver().to_owned();
    let time_frame = |frame_number| -> Result<TimedFrame, Box<dyn Error>> {
        let start = Instant::now();
        // The shapes move by the same amount however long a frame takes, so that every run draws
        // the same frames.
        added_shapes.move_to(BETWEEN_FRAMES * frame_number, entities);
        let PictureDrawTimes {
            waited,
            graphics,
            submit_to_finished,
        } = renderer.draw(entities, camera)?;
        Ok(TimedFrame {
            processor: start.elapsed() - waited,
            graphics,
            submit_to_finished,
        })
    };
    let frames = (0..)
        .take(WARM_UP_FRAMES + TIMED_FRAMES)
        .map(time_frame)
        .collect::<Result<Vec<_>, _>>();
    let mut frames = renderer.close(frames)?;
    Ok((driver, frames.split_off(WARM_UP_FRAMES)))
}

pub fn table(frames: &[TimedFrame]) -> String {
    let mut table = format!("{:<18} {:>8} {:>8}\n", "", "median", "worst");
    let mut add_row = |label, time_of: fn(&TimedFrame) -> Option<Duration>| {
        let mut times: Vec<_> = frames.iter().filter_map(time_of).collect();
        times.sort();
        let [median, worst] = [times.get(times.len() / 2), times.last()]
            .map(|time| time.map_or("n/a".into(), |&time| milliseconds(time)));
        table += &format!("{label:<18} {median:>8} {worst:>8}\n");
    };
    add_row("Processor", |frame| Some(frame.processor));
    add_row("Graphics", |frame| frame.graphics);
    add_row("Submit to finished", |frame| Some(frame.submit_to_finished));
    add_row("Whole frame", |frame| {
        Some(frame.processor + frame.submit_to_finished)
    });
    table
}

pub fn milliseconds(time: Duration) -> String {
    format!("{:.1} ms", time.as_secs_f64() * 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(processor: u64, graphics: Option<u64>, submit_to_finished: u64) -> TimedFrame {
        TimedFrame {
            processor: Duration::from_micros(processor),
            graphics: graphics.map(Duration::from_micros),
            submit_to_finished: Duration::from_micros(submit_to_finished),
        }
    }

    #[test]
    fn shows_the_median_and_the_worst_of_each_time() {
        let frames = [
            frame(500, Some(1400), 1500),
            frame(300, Some(1200), 1900),
            frame(100, Some(1100), 1300),
        ];
        assert_eq!(
            table(&frames),
            "                     median    worst
Processor            0.3 ms   0.5 ms
Graphics             1.2 ms   1.4 ms
Submit to finished   1.5 ms   1.9 ms
Whole frame          2.0 ms   2.2 ms
"
        );
    }

    #[test]
    fn takes_the_median_of_the_graphics_times_it_has() {
        let frames =
            [None, None, Some(1000), Some(1200), Some(1400)].map(|time| frame(300, time, 1500));
        assert_eq!(
            table(&frames),
            "                     median    worst
Processor            0.3 ms   0.3 ms
Graphics             1.2 ms   1.4 ms
Submit to finished   1.5 ms   1.5 ms
Whole frame          1.8 ms   1.8 ms
"
        );
    }

    #[test]
    fn a_missing_graphics_time_is_not_available() {
        assert_eq!(
            table(&[frame(300, None, 1500)]),
            "                     median    worst
Processor            0.3 ms   0.3 ms
Graphics                n/a      n/a
Submit to finished   1.5 ms   1.5 ms
Whole frame          1.8 ms   1.8 ms
"
        );
    }

    mod needs_vulkan {
        use glam::DVec3;
        use world::Viewpoint;

        use super::*;

        #[test]
        fn the_added_shapes_move() {
            let viewpoint = Viewpoint {
                name: "front".into(),
                position: DVec3::Z,
                look_at: DVec3::ZERO,
            };
            let mut entities = vec![];
            let shapes = AddedShapes::add_to(&mut entities, 1, &viewpoint, 1.0);
            let start = entities[0].position;
            let camera = Camera::looking_at(viewpoint.position, viewpoint.look_at).unwrap();
            draw_frames(&mut entities, &shapes, &camera, 8, 8).unwrap();
            assert_ne!(entities[0].position, start);
        }
    }
}
