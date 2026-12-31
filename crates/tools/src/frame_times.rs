use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

const COVERED_BY_WORST: Duration = Duration::from_secs(1);
const BETWEEN_CHANGES: Duration = Duration::from_millis(250);

struct Frame {
    finished: Instant,
    processor: Duration,
    graphics: Option<Duration>,
}

#[derive(Default)]
pub struct FrameTimes {
    recent: VecDeque<Frame>,
    text: String,
    changed: Option<Instant>,
}

impl FrameTimes {
    pub fn add(&mut self, finished: Instant, processor: Duration, graphics: Option<Duration>) {
        self.recent.push_back(Frame {
            finished,
            processor,
            graphics,
        });
    }

    /// The latest of each time and the worst in the last second, or "n/a" if that second has none.
    /// Changes four times a second, so that you can read it.
    pub fn text(&mut self, now: Instant) -> &str {
        while self
            .recent
            .pop_front_if(|frame| now - frame.finished >= COVERED_BY_WORST)
            .is_some()
        {}
        if self
            .changed
            .is_none_or(|changed| now - changed >= BETWEEN_CHANGES)
        {
            self.text = format!(
                "{}\n{}",
                line("Processor", self.recent.iter().map(|frame| frame.processor)),
                line(
                    "Graphics",
                    self.recent.iter().filter_map(|frame| frame.graphics)
                )
            );
            // With no times to show, the next frame's shouldn't wait for a quarter of a second.
            self.changed = self.recent.back().map(|_| now);
        }
        &self.text
    }
}

fn line(name: &str, times: impl DoubleEndedIterator<Item = Duration> + Clone) -> String {
    let milliseconds = |time: Option<Duration>| {
        time.map_or("n/a".to_owned(), |time| {
            format!("{:.1} ms", time.as_secs_f64() * 1000.0)
        })
    };
    format!(
        "{name:<9} {:>7}   worst {}",
        milliseconds(times.clone().next_back()),
        milliseconds(times.max())
    )
}
