#!/bin/bash
# Usage: ./run.sh setup | cpp | rust
set -e
cd "$(dirname "$0")"

if [ "$(uname)" = Darwin ]; then
    sdk=$(ls -d "$HOME"/VulkanSDK/*/ 2>/dev/null | sort -V | tail -1)
    if [ -z "$sdk" ]; then
        echo "Install the Vulkan SDK first: https://vulkan.lunarg.com/sdk/home#mac"
        exit 1
    fi
    source "${sdk}setup-env.sh"
    export PATH="$HOME/.cargo/bin:$PATH"
fi

case "$1" in
setup)
    command -v brew >/dev/null || { echo "Install Homebrew first: https://brew.sh"; exit 1; }
    brew install cmake ninja sdl3 pkgconf
    command -v cargo >/dev/null || curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    ;;
cpp)
    cmake -S cpp -B cpp/build -G Ninja
    cmake --build cpp/build
    ./cpp/build/cube
    ;;
rust)
    cd rust && cargo run
    ;;
*)
    echo "Usage: ./run.sh setup | cpp | rust"
    exit 1
    ;;
esac
