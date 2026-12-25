mod gpu;
mod renderer;
mod screenshot;
mod window;

// `?` on any error type (SDL, Vulkan, file) converts into this.
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => window::run(),
        ["--screenshot", path] => screenshot::save(path),
        _ => Err("usage: cube [--screenshot <file.ppm>]".into()),
    }
}
