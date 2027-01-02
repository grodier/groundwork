mod flying;

use std::{
    error::Error,
    iter, thread,
    time::{Duration, Instant},
};

use sdl3::{
    EventPump, Sdl,
    event::{Event, WindowEvent},
    hint,
    keyboard::{KeyboardState, Scancode},
    mouse::MouseButton,
    video::Window,
};

use render::{Camera, WindowRenderer};
use tools::{AddedShapes, DebugText, TextPanel};
use world::Entity;

pub use flying::{Keys, fly, turn};

pub fn run(
    entities: &mut [Entity],
    added_shapes: &AddedShapes,
    start: Camera,
) -> Result<(), Box<dyn Error>> {
    // Otherwise the click that brings the window to the front only does that, and flying again
    // takes a second one.
    hint::set(hint::names::MOUSE_FOCUS_CLICKTHROUGH, "1");
    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    if let Err(error) = video.vulkan_load_library(render::VULKAN_LIBRARY) {
        render::check_vulkan()?;
        return Err(error.into());
    }
    let mut window = video
        .window("Groundwork", 1280, 720)
        .vulkan()
        .resizable()
        .high_pixel_density()
        .build()?;
    window.set_minimum_size(384, 216)?;
    let mut events = sdl.event_pump()?;

    let extensions = window.vulkan_instance_extensions()?;
    let mut renderer = unsafe {
        WindowRenderer::new(extensions, |instance| {
            Ok(window.vulkan_create_surface(instance as _)? as u64)
        })?
    };
    let (width, height) = window.size_in_pixels();
    println!(
        "Opened a window of {width}x{height} pixels with {}",
        renderer.driver()
    );
    let result = fly_until_closed(
        &sdl,
        &window,
        &mut events,
        &mut renderer,
        entities,
        added_shapes,
        start,
    );
    renderer.close(result)
}

/// The width and height of the main display in pixels. `None` without a display.
pub fn main_display_size() -> Option<(u32, u32)> {
    // Otherwise the Mac shows an icon in the Dock and may take the keyboard from the terminal.
    hint::set("SDL_MAC_BACKGROUND_APP", "1");
    let video = sdl3::init().ok()?.video().ok()?;
    let mode = video.get_primary_display().ok()?.get_mode().ok()?;
    // SDL gives a Mac's width and height in points, and a Retina display has 2 pixels to a point.
    let pixels = |length: i32| (length as f32 * mode.pixel_density).round() as u32;
    Some((pixels(mode.w), pixels(mode.h)))
}

pub fn text_from_camera<'a>(
    debug_text: &'a mut DebugText,
    now: Instant,
    camera: &Camera,
) -> &'a str {
    debug_text.text(now, camera.position, camera.yaw, camera.pitch)
}

fn fly_until_closed(
    sdl: &Sdl,
    window: &Window,
    events: &mut EventPump,
    renderer: &mut WindowRenderer,
    entities: &mut [Entity],
    added_shapes: &AddedShapes,
    mut camera: Camera,
) -> Result<(), Box<dyn Error>> {
    let mut awaits_first_focus = true;
    let mut has_mouse = false;
    let mut skips_next_motion = false;
    let opened = Instant::now();
    let mut last_frame = opened;
    let mut debug_text = DebugText::default();
    let mut text_panel = TextPanel::default();
    loop {
        // On the Mac, this blocks for as long as you drag the window's edge. That isn't our work, so
        // the frame starts after it. With no first event, polling again could block again.
        let first_event = events.poll_event();
        let started = Instant::now();
        let new_events = first_event.map(|first| iter::once(first).chain(events.poll_iter()));
        for event in new_events.into_iter().flatten() {
            let had_mouse = has_mouse;
            match event {
                Event::Quit { .. } => return Ok(()),
                Event::Window {
                    win_event: WindowEvent::FocusGained,
                    ..
                } if awaits_first_focus => {
                    awaits_first_focus = false;
                    has_mouse = true;
                }
                Event::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    ..
                } => has_mouse = true,
                Event::KeyDown {
                    scancode: Some(Scancode::Escape),
                    ..
                }
                | Event::Window {
                    win_event: WindowEvent::FocusLost,
                    ..
                } => has_mouse = false,
                Event::MouseMotion { xrel, yrel, .. } if has_mouse => {
                    if !skips_next_motion {
                        turn(&mut camera, xrel, yrel);
                    }
                    skips_next_motion = false;
                }
                _ => {}
            }
            if has_mouse != had_mouse {
                sdl.mouse().set_relative_mouse_mode(window, has_mouse);
                // On the Mac, SDL's first motion after this can include how far the mouse moved in
                // other apps.
                skips_next_motion = has_mouse;
            }
        }

        if has_mouse {
            let keys = held_keys(&events.keyboard_state());
            fly(&mut camera, &keys, started - last_frame);
        }
        last_frame = started;

        if window.is_minimized() {
            thread::sleep(Duration::from_millis(100));
            continue;
        }
        added_shapes.move_to(started - opened, entities);
        let text = text_from_camera(&mut debug_text, started, &camera);
        let pixels_per_point = window.pixel_density();
        if let Some(laid_out) = text_panel.lay_out(text, pixels_per_point) {
            renderer.set_text(
                laid_out.primitives,
                laid_out.new_font_image,
                pixels_per_point,
            );
        }
        let (width, height) = window.size_in_pixels();
        if let Some(times) = renderer.draw(entities, &camera, width, height)? {
            let finished = Instant::now();
            debug_text.add_frame(finished, finished - started - times.waited, times.graphics);
        }
    }
}

fn held_keys(keyboard: &KeyboardState) -> Keys {
    let is_held = |scancode| keyboard.is_scancode_pressed(scancode);
    Keys {
        forward: is_held(Scancode::W),
        back: is_held(Scancode::S),
        left: is_held(Scancode::A),
        right: is_held(Scancode::D),
        up: is_held(Scancode::E),
        down: is_held(Scancode::Q),
        fast: is_held(Scancode::LShift) || is_held(Scancode::RShift),
    }
}
