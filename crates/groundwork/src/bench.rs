use std::{
    error::Error,
    time::{Duration, Instant},
};

use render::{BenchRenderer, Camera, FrameTimes};
use world::Entity;

const WARM_UP_FRAMES: usize = 10;
const TIMED_FRAMES: usize = 300;

pub struct TimedFrame {
    processor: Duration,
    graphics: Option<Duration>,
    submit_to_finished: Duration,
}

/// Returns the name of the graphics driver and the times of each frame.
pub fn draw_frames(
    entities: &[Entity],
    camera: &Camera,
    width: u32,
    height: u32,
) -> Result<(String, Vec<TimedFrame>), Box<dyn Error>> {
    let mut renderer = BenchRenderer::new(width, height)?;
    let driver = renderer.driver().to_owned();
    let mut draw = || -> Result<TimedFrame, Box<dyn Error>> {
        let start = Instant::now();
        let FrameTimes {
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
    let frames = (0..WARM_UP_FRAMES + TIMED_FRAMES)
        .map(|_| draw())
        .collect::<Result<Vec<_>, _>>();
    let mut frames = renderer.close(frames)?;
    Ok((driver, frames.split_off(WARM_UP_FRAMES)))
}

pub fn table(frames: &[TimedFrame]) -> String {
    let mut table = format!("{:<18} {:>8} {:>8}\n", "", "median", "worst");
    let mut add_row = |label, time_of: fn(&TimedFrame) -> Option<Duration>| {
        // A missing time sorts below the rest, so the worst is still the worst that was measured.
        let mut times: Vec<_> = frames.iter().map(time_of).collect();
        times.sort();
        let [median, worst] = [times.len() / 2, times.len() - 1]
            .map(|index| times[index].map_or("n/a".into(), milliseconds));
        table += &format!("{label:<18} {median:>8} {worst:>8}\n");
    };
    add_row("Processor", |frame| Some(frame.processor));
    add_row("Graphics", |frame| {
        // The graphics chip can't have worked for longer than we waited for it, so its clock was
        // wrong.
        frame
            .graphics
            .filter(|&graphics| graphics <= frame.submit_to_finished)
    });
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
    fn a_missing_or_impossible_graphics_time_is_not_available() {
        let missing = frame(300, None, 1500);
        let longer_than_the_wait = frame(300, Some(1501), 1500);
        assert_eq!(
            table(&[missing, longer_than_the_wait]),
            "                     median    worst
Processor            0.3 ms   0.3 ms
Graphics                n/a      n/a
Submit to finished   1.5 ms   1.5 ms
Whole frame          1.8 ms   1.8 ms
"
        );
    }
}
