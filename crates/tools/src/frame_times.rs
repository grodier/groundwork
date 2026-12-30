use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

const COVERED_BY_WORST: Duration = Duration::from_secs(1);
const BETWEEN_CHANGES: Duration = Duration::from_millis(250);

struct Frame {
    finished: Instant,
    processor: Duration,
}

#[derive(Default)]
pub struct FrameTimes {
    recent: VecDeque<Frame>,
    text: String,
    changed: Option<Instant>,
}

impl FrameTimes {
    pub fn add(&mut self, finished: Instant, processor: Duration) {
        self.recent.push_back(Frame {
            finished,
            processor,
        });
    }

    /// The latest frame's time and the worst in the last second, or "n/a" if no frame finished in
    /// that second. Changes four times a second, so that you can read it.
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
            let times = || self.recent.iter().map(|frame| frame.processor);
            self.text = line("Processor", times().next_back(), times().max());
            // With no times to show, the next frame's shouldn't wait for a quarter of a second.
            self.changed = self.recent.back().map(|_| now);
        }
        &self.text
    }
}

fn line(name: &str, latest: Option<Duration>, worst: Option<Duration>) -> String {
    let milliseconds = |time: Option<Duration>| {
        time.map_or("n/a".to_owned(), |time| {
            format!("{:.1} ms", time.as_secs_f64() * 1000.0)
        })
    };
    format!(
        "{name:<9} {:>7}   worst {}",
        milliseconds(latest),
        milliseconds(worst)
    )
}
