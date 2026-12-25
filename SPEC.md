# Language test: square and cube (throwaway code, never merged)

Build the program below in your language's folder only. Do not read the other folder.

## Behaviour
- SDL3 window, 1280x720, titled "cube (C++)" or "cube (Rust)".
- Vulkan 1.3 called directly (C++: the official headers, C or vulkan.hpp; Rust: `ash`). No wrapper that hides Vulkan. Small helpers such as VMA/gpu-allocator are not needed.
- A flat ground square and one cube standing on it, spinning slowly, seen by a perspective camera, with depth testing. Square and cube differ in colour.
- Shader: `../shared/cube.slang`, compiled to SPIR-V with `slangc` as part of the build. Do not edit it in step 1.
- Window resize works. Closing the window or Escape exits cleanly.
- `--screenshot <file.ppm>`: render one frame at a fixed time (t=1.0) with no window or display, write it, exit. Must work on Linux with lavapipe.
- Debug builds enable Vulkan validation when the layer is present; validation errors are printed.

## Platforms
Linux (test here) and Apple Silicon macOS with the LunarG Vulkan SDK (cannot test here: handle portability enumeration/subset, and write `README.md` with the exact Mac build and run commands). The user is on the latest macOS.

## Code
Written for a reader who knows some C++ (SDL3, OpenGL), is learning Rust, and is new to Vulkan. Plain and short beats clever. No abstraction the program does not need.

## Mistake log
Keep `../logs/<cpp|rust>.md`. Append one line for EVERY failed build, Vulkan validation error, crash, or wrong picture, as it happens: what broke, why, and whether the compiler, validation, a crash or looking at the picture caught it. Honest and complete matters more than a clean record. Don't commit; the coordinator does.
