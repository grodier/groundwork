# cube (C++)

A ground square and a spinning cube in Vulkan 1.3. Escape or closing the window quits.

## macOS (Apple Silicon)

Not yet tested on a Mac.

1. Install the [LunarG Vulkan SDK](https://vulkan.lunarg.com/sdk/home#mac). It includes MoltenVK, `slangc` and the validation layer.
2. `brew install cmake ninja sdl3` (and `xcode-select --install` if you have no compiler).
3. From this folder, with your SDK version in the path:

```sh
source ~/VulkanSDK/<version>/setup-env.sh
cmake -S . -B build -G Ninja
cmake --build build
./build/cube
./build/cube --screenshot shot.ppm
```

If the window fails with a "Vulkan library" error, run
`SDL_VULKAN_LIBRARY="$VULKAN_SDK/lib/libvulkan.dylib" ./build/cube`.

## Linux

Needs `slangc`, SDL3, the Vulkan headers and loader, CMake and Ninja.

```sh
cmake -S . -B build -G Ninja
cmake --build build
./build/cube
```

The default build is Debug, with validation on. Add `-DCMAKE_BUILD_TYPE=Release` to turn it off.
