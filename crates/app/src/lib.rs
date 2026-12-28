use std::{error::Error, time::Duration};

use sdl3::{EventPump, event::Event, video::Window};

use render::WindowRenderer;

pub fn run() -> Result<(), Box<dyn Error>> {
    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    video
        .vulkan_load_library(render::VULKAN_LIBRARY)
        .map_err(|error| {
            format!("Vulkan isn't installed. Run ./setup.sh to fix this. ({error})")
        })?;
    let mut window = video
        .window("Groundwork", 1280, 720)
        .vulkan()
        .resizable()
        .high_pixel_density()
        .build()?;
    window.set_minimum_size(320, 180)?;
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
    let drawn = draw_until_closed(&window, &mut events, &mut renderer);
    renderer.close(drawn)
}

fn draw_until_closed(
    window: &Window,
    events: &mut EventPump,
    renderer: &mut WindowRenderer,
) -> Result<(), Box<dyn Error>> {
    loop {
        let mut next = None;
        if window.is_minimized() {
            next = events.wait_event_timeout(Duration::from_millis(250));
        }
        for event in next.into_iter().chain(events.poll_iter()) {
            if let Event::Quit { .. } = event {
                return Ok(());
            }
        }
        if !window.is_minimized() {
            let (width, height) = window.size_in_pixels();
            renderer.draw(width, height)?;
        }
    }
}
