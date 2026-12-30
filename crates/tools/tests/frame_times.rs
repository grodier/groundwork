use std::time::{Duration, Instant};

use tools::FrameTimes;

/// Adds frames given as when each finished and how long it took, then reads the text.
fn text_after(frames: &[(u64, u64)], now: u64) -> String {
    let start = Instant::now();
    let mut times = FrameTimes::default();
    for &(finished_ms, took_us) in frames {
        times.add(
            start + Duration::from_millis(finished_ms),
            Duration::from_micros(took_us),
        );
    }
    times.text(start + Duration::from_millis(now)).to_owned()
}

#[test]
fn shows_the_latest_frame_and_the_worst_in_the_last_second() {
    let frames = [(0, 500), (100, 900), (200, 400)];
    assert_eq!(text_after(&frames, 210), "Processor  0.4 ms   worst 0.9 ms");
}

#[test]
fn a_slow_frame_stops_counting_after_exactly_a_second() {
    let frames = [(500, 12_340), (900, 700), (1400, 400)];
    assert_eq!(
        text_after(&frames, 1499),
        "Processor  0.4 ms   worst 12.3 ms"
    );
    assert_eq!(
        text_after(&frames, 1500),
        "Processor  0.4 ms   worst 0.7 ms"
    );
}

#[test]
fn old_frames_never_show_after_a_gap() {
    let start = Instant::now();
    let at = |milliseconds| start + Duration::from_millis(milliseconds);
    let mut times = FrameTimes::default();
    assert_eq!(times.text(at(0)), "Processor     n/a   worst n/a");
    times.add(at(10), Duration::from_millis(30));
    assert_eq!(times.text(at(10)), "Processor 30.0 ms   worst 30.0 ms");

    assert_eq!(times.text(at(60_000)), "Processor     n/a   worst n/a");
    times.add(at(60_010), Duration::from_micros(500));
    assert_eq!(times.text(at(60_010)), "Processor  0.5 ms   worst 0.5 ms");
}

#[test]
fn changes_four_times_a_second() {
    let start = Instant::now();
    let mut times = FrameTimes::default();
    let mut seen = vec![];
    for frame in 0..100 {
        let now = start + Duration::from_millis(frame * 10);
        times.add(now, Duration::from_micros((frame + 1) * 100));
        let text = times.text(now).to_owned();
        if seen.last() != Some(&text) {
            seen.push(text);
        }
    }
    assert_eq!(
        seen,
        [
            "Processor  0.1 ms   worst 0.1 ms",
            "Processor  2.6 ms   worst 2.6 ms",
            "Processor  5.1 ms   worst 5.1 ms",
            "Processor  7.6 ms   worst 7.6 ms",
        ]
    );
}
