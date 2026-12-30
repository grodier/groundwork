# 2. Vulkan is the only graphics layer for now

Status: accepted, December 2026. Revisit after the Metal comparison (#23).

## Context
The Mac is our first platform, but Vulkan runs there through a translation layer. Unreal, Unity and Godot use Apple's Metal on the Mac. Agents test on Linux, which has no Metal.

## Decision
Vulkan everywhere. On the Mac, only through KosmicKrisp, which needs an Apple chip and macOS 26 or later. All Vulkan code stays in the renderer, except the SDL calls in `app` that connect the window to Vulkan.

## Rejected
- **Metal and Vulkan from the start.** Every graphics feature would be built and reviewed twice, behind a shared layer we'd have to guess at.
- **A ready-made layer such as wgpu.** Newer graphics features arrive late, and it hides much of what George wants to learn.
- **MoltenVK**, the older translation layer. Khronos has deprecated it.

## Enforced by
The PR check that keeps `ash` inside the renderer (#6), and the start-up check for KosmicKrisp (#7).

## Consequences
We may be slower on the Mac than Metal would be. After block 1 we build the same scene in Metal, measure the gap and decide before block 4.
