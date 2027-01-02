use std::time::{Duration, Instant};

use glam::{DVec3, dvec3};
use tools::DebugText;

fn text_after(frames: &[(u64, u64, Option<u64>)], now: u64) -> String {
    let start = Instant::now();
    let mut debug_text = DebugText::default();
    for &(finished_ms, processor_us, graphics_us) in frames {
        debug_text.add_frame(
            start + Duration::from_millis(finished_ms),
            Duration::from_micros(processor_us),
            graphics_us.map(Duration::from_micros),
        );
    }
    speed_text(&mut debug_text, start + Duration::from_millis(now))
}

fn speed_text(debug_text: &mut DebugText, now: Instant) -> String {
    let text = debug_text.text(now, DVec3::ZERO, 0.0, 0.0);
    let (speed, place) = text.split_once("\n\n").unwrap();
    assert_eq!(place, "Position   0, 0, 0\nFacing     north, level");
    speed.to_owned()
}

fn place_text(position: DVec3, yaw_degrees: f64, pitch_degrees: f64) -> String {
    let mut debug_text = DebugText::default();
    let (yaw, pitch) = (yaw_degrees.to_radians(), pitch_degrees.to_radians());
    let text = debug_text.text(Instant::now(), position, yaw, pitch);
    text.split_once("\n\n").unwrap().1.to_owned()
}

#[test]
fn shows_speed_and_place_together() {
    let start = Instant::now();
    let mut debug_text = DebugText::default();
    for frame in 0..=60 {
        let (processor, graphics) = if frame == 30 {
            (900, 1600)
        } else {
            (400, 1200)
        };
        debug_text.add_frame(
            start + Duration::from_secs(1) * frame / 60,
            Duration::from_micros(processor),
            Some(Duration::from_micros(graphics)),
        );
    }
    let position = dvec3(900.0, 100.0, -4000.0);
    let (yaw, pitch) = (45_f64.to_radians(), 12_f64.to_radians());
    assert_eq!(
        debug_text.text(start + Duration::from_secs(1), position, yaw, pitch),
        "60 FPS
              now   slowest in last second
Processor  0.4 ms   0.9 ms
Graphics   1.2 ms   1.6 ms

Position   900, 100, -4000
Facing     north-west, 12° up"
    );
}

#[test]
fn a_frame_without_a_graphics_time_leaves_the_one_before() {
    assert_eq!(
        text_after(&[(0, 500, None), (100, 400, None)], 110),
        "n/a FPS
              now   slowest in last second
Processor  0.4 ms   0.5 ms
Graphics      n/a      n/a"
    );
    let frames = [(0, 500, None), (100, 300, Some(1200)), (200, 400, None)];
    assert_eq!(
        text_after(&frames, 210),
        "n/a FPS
              now   slowest in last second
Processor  0.4 ms   0.5 ms
Graphics   1.2 ms   1.2 ms"
    );
}

#[test]
fn a_slow_frame_stops_counting_after_exactly_a_second() {
    let frames = [
        (500, 12_340, Some(123_450)),
        (900, 700, Some(1600)),
        (1400, 400, Some(1200)),
    ];
    assert_eq!(
        text_after(&frames, 1499),
        "n/a FPS
              now   slowest in last second
Processor  0.4 ms  12.3 ms
Graphics   1.2 ms 123.5 ms"
    );
    assert_eq!(
        text_after(&frames, 1500),
        "2 FPS
              now   slowest in last second
Processor  0.4 ms   0.7 ms
Graphics   1.2 ms   1.6 ms"
    );
}

#[test]
fn fps_counts_only_whole_seconds_of_drawing() {
    let start = Instant::now();
    let at = |milliseconds| start + Duration::from_millis(milliseconds);
    let mut debug_text = DebugText::default();
    let mut last_fps = |from: u64, to: u64, frame_ms: u64| {
        let mut text = String::new();
        for started in (from..=to).step_by(frame_ms as usize) {
            text = speed_text(&mut debug_text, at(started));
            debug_text.add_frame(at(started + frame_ms), Duration::ZERO, None);
        }
        text.lines().next().unwrap().to_owned()
    };
    assert_eq!(last_fps(0, 1000, 10), "n/a FPS");
    assert_eq!(last_fps(1010, 2000, 10), "100 FPS");
    assert_eq!(last_fps(2010, 3500, 20), "50 FPS");

    assert_eq!(last_fps(60_000, 61_000, 20), "n/a FPS");
    assert_eq!(last_fps(61_020, 61_500, 20), "50 FPS");

    assert_eq!(last_fps(61_520, 70_000, 400), "3 FPS");
}

#[test]
fn a_frame_slower_than_a_second_still_counts() {
    let start = Instant::now();
    let mut debug_text = DebugText::default();
    let mut text = String::new();
    for frame in 0..3 {
        let finished = start + Duration::from_millis(1500) * frame;
        debug_text.add_frame(finished, Duration::from_millis(1500), None);
        text = speed_text(&mut debug_text, finished);
    }
    assert_eq!(
        text,
        "1 FPS
              now   slowest in last second
Processor 1500.0 ms 1500.0 ms
Graphics      n/a      n/a"
    );
}

#[test]
fn old_frames_never_show_after_a_gap() {
    let nothing = "n/a FPS
              now   slowest in last second
Processor     n/a      n/a
Graphics      n/a      n/a";
    let start = Instant::now();
    let at = |milliseconds| start + Duration::from_millis(milliseconds);
    let mut debug_text = DebugText::default();
    assert_eq!(speed_text(&mut debug_text, at(0)), nothing);
    debug_text.add_frame(
        at(10),
        Duration::from_millis(30),
        Some(Duration::from_millis(40)),
    );
    assert_eq!(
        speed_text(&mut debug_text, at(10)),
        "n/a FPS
              now   slowest in last second
Processor 30.0 ms  30.0 ms
Graphics  40.0 ms  40.0 ms"
    );

    assert_eq!(speed_text(&mut debug_text, at(60_000)), nothing);
    debug_text.add_frame(
        at(60_010),
        Duration::from_micros(500),
        Some(Duration::from_micros(600)),
    );
    assert_eq!(
        speed_text(&mut debug_text, at(60_010)),
        "n/a FPS
              now   slowest in last second
Processor  0.5 ms   0.5 ms
Graphics   0.6 ms   0.6 ms"
    );
}

#[test]
fn everything_changes_four_times_a_second() {
    let start = Instant::now();
    let mut debug_text = DebugText::default();
    let mut seen = vec![];
    for frame in 0..100 {
        let now = start + Duration::from_millis(frame * 10);
        let took = Duration::from_micros((frame + 1) * 100);
        debug_text.add_frame(now, took, Some(took * 2));
        let moved = frame as f64;
        let text = debug_text
            .text(now, DVec3::X * moved, 0.0, moved.to_radians())
            .to_owned();
        if seen.last() != Some(&text) {
            seen.push(text);
        }
    }
    assert_eq!(
        seen,
        [
            "n/a FPS
              now   slowest in last second
Processor  0.1 ms   0.1 ms
Graphics   0.2 ms   0.2 ms

Position   0, 0, 0
Facing     north, level",
            "n/a FPS
              now   slowest in last second
Processor  2.6 ms   2.6 ms
Graphics   5.2 ms   5.2 ms

Position   25, 0, 0
Facing     north, 25° up",
            "n/a FPS
              now   slowest in last second
Processor  5.1 ms   5.1 ms
Graphics  10.2 ms  10.2 ms

Position   50, 0, 0
Facing     north, 50° up",
            "n/a FPS
              now   slowest in last second
Processor  7.6 ms   7.6 ms
Graphics  15.2 ms  15.2 ms

Position   75, 0, 0
Facing     north, 75° up",
        ]
    );
}

#[test]
fn position_is_in_whole_metres() {
    for (position, expected) in [
        (dvec3(-0.4, 0.4, -0.0), "0, 0, 0"),
        (dvec3(-0.6, 1.6, -1.4), "-1, 2, -1"),
        (
            dvec3(-123_456.7, 10_000.2, 1_234_567.0),
            "-123457, 10000, 1234567",
        ),
    ] {
        assert_eq!(
            place_text(position, 0.0, 0.0),
            format!("Position   {expected}\nFacing     north, level")
        );
    }
}

#[test]
fn faces_eight_directions_up_down_and_level() {
    let assert_facing = |yaw, pitch, expected: &str| {
        assert_eq!(
            place_text(DVec3::ZERO, yaw, pitch),
            format!("Position   0, 0, 0\nFacing     {expected}"),
            "yaw {yaw}, pitch {pitch}"
        );
    };
    for (yaw, direction) in [
        (0.0, "north"),
        (45.0, "north-west"),
        (90.0, "west"),
        (135.0, "south-west"),
        (180.0, "south"),
        (225.0, "south-east"),
        (270.0, "east"),
        (315.0, "north-east"),
    ] {
        for turn in [-22.0, 0.0, 22.0, 360.0, -360.0, -3622.0] {
            assert_facing(yaw + turn, 0.0, &format!("{direction}, level"));
            assert_facing(yaw + turn, 12.0, &format!("{direction}, 12° up"));
            assert_facing(yaw + turn, -12.0, &format!("{direction}, 12° down"));
        }
    }
    for (pitch, tilt) in [
        (90.0, "90° up"),
        (0.6, "1° up"),
        (0.4, "level"),
        (-0.4, "level"),
        (-0.6, "1° down"),
        (-90.0, "90° down"),
    ] {
        assert_facing(0.0, pitch, &format!("north, {tilt}"));
    }
}
