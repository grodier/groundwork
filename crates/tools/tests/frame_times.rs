use std::time::{Duration, Instant};

use tools::FrameTimes;

fn text_after(frames: &[(u64, u64, Option<u64>)], now: u64) -> String {
    let start = Instant::now();
    let mut times = FrameTimes::default();
    for &(finished_ms, processor_us, graphics_us) in frames {
        times.add(
            start + Duration::from_millis(finished_ms),
            Duration::from_micros(processor_us),
            graphics_us.map(Duration::from_micros),
        );
    }
    times.text(start + Duration::from_millis(now)).to_owned()
}

#[test]
fn shows_the_latest_frame_and_the_worst_in_the_last_second() {
    let frames = [
        (0, 500, Some(1100)),
        (100, 900, Some(1600)),
        (200, 400, Some(1200)),
    ];
    assert_eq!(
        text_after(&frames, 210),
        "Processor  0.4 ms   worst 0.9 ms
Graphics   1.2 ms   worst 1.6 ms"
    );
}

#[test]
fn a_frame_without_a_graphics_time_leaves_the_one_before() {
    assert_eq!(
        text_after(&[(0, 500, None), (100, 400, None)], 110),
        "Processor  0.4 ms   worst 0.5 ms
Graphics      n/a   worst n/a"
    );
    let frames = [(0, 500, None), (100, 300, Some(1200)), (200, 400, None)];
    assert_eq!(
        text_after(&frames, 210),
        "Processor  0.4 ms   worst 0.5 ms
Graphics   1.2 ms   worst 1.2 ms"
    );
}

#[test]
fn a_slow_frame_stops_counting_after_exactly_a_second() {
    let frames = [
        (500, 12_340, Some(23_450)),
        (900, 700, Some(1600)),
        (1400, 400, Some(1200)),
    ];
    assert_eq!(
        text_after(&frames, 1499),
        "Processor  0.4 ms   worst 12.3 ms
Graphics   1.2 ms   worst 23.4 ms"
    );
    assert_eq!(
        text_after(&frames, 1500),
        "Processor  0.4 ms   worst 0.7 ms
Graphics   1.2 ms   worst 1.6 ms"
    );
}

#[test]
fn old_frames_never_show_after_a_gap() {
    let nothing = "Processor     n/a   worst n/a
Graphics      n/a   worst n/a";
    let start = Instant::now();
    let at = |milliseconds| start + Duration::from_millis(milliseconds);
    let mut times = FrameTimes::default();
    assert_eq!(times.text(at(0)), nothing);
    times.add(
        at(10),
        Duration::from_millis(30),
        Some(Duration::from_millis(40)),
    );
    assert_eq!(
        times.text(at(10)),
        "Processor 30.0 ms   worst 30.0 ms
Graphics  40.0 ms   worst 40.0 ms"
    );

    assert_eq!(times.text(at(60_000)), nothing);
    times.add(
        at(60_010),
        Duration::from_micros(500),
        Some(Duration::from_micros(600)),
    );
    assert_eq!(
        times.text(at(60_010)),
        "Processor  0.5 ms   worst 0.5 ms
Graphics   0.6 ms   worst 0.6 ms"
    );
}

#[test]
fn changes_four_times_a_second() {
    let start = Instant::now();
    let mut times = FrameTimes::default();
    let mut seen = vec![];
    for frame in 0..100 {
        let now = start + Duration::from_millis(frame * 10);
        let took = Duration::from_micros((frame + 1) * 100);
        times.add(now, took, Some(took * 2));
        let text = times.text(now).to_owned();
        if seen.last() != Some(&text) {
            seen.push(text);
        }
    }
    assert_eq!(
        seen,
        [
            "Processor  0.1 ms   worst 0.1 ms
Graphics   0.2 ms   worst 0.2 ms",
            "Processor  2.6 ms   worst 2.6 ms
Graphics   5.2 ms   worst 5.2 ms",
            "Processor  5.1 ms   worst 5.1 ms
Graphics  10.2 ms   worst 10.2 ms",
            "Processor  7.6 ms   worst 7.6 ms
Graphics  15.2 ms   worst 15.2 ms",
        ]
    );
}
