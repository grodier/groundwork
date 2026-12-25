# cube (Rust)

A spinning cube on a ground square, drawn with Vulkan through `ash`.

## Linux

Needs Rust 1.85+, SDL3, pkg-config, the Vulkan loader and driver, and `slangc` on `PATH`.

```sh
cargo run                                  # window; Escape quits
cargo run -- --screenshot shot.ppm         # one frame, no display needed
```

## macOS (Apple Silicon)

Not yet run on a Mac.

One-time set-up:

1. Install Rust from <https://rustup.rs>.
2. Install the macOS Vulkan SDK from <https://vulkan.lunarg.com/sdk/home>. It includes
   MoltenVK, the validation layers and `slangc`.
3. Install SDL3 with Homebrew: `brew install sdl3 pkgconf`

In each new terminal, from this folder (put your SDK version in the path):

```sh
source ~/VulkanSDK/<version>/setup-env.sh
cargo run
cargo run -- --screenshot shot.ppm
```

`setup-env.sh` tells the program where the Vulkan library, driver and layers are.

## Notes

- `cargo run` is a debug build with Vulkan validation on; `cargo run --release` turns it off.
- To use another shader compiler: `SLANGC=/path/to/slangc cargo build`.
