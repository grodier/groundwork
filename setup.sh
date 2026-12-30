#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

if [ "$(uname)" = Darwin ]; then
  for file in \
    lib/libvulkan.dylib \
    share/vulkan/explicit_layer.d/VkLayer_khronos_validation.json \
    share/vulkan/icd.d/libkosmickrisp_icd.json; do
    # GitHub's Macs lack the Metal 4 that KosmicKrisp needs, so the check there does without Vulkan.
    if [ -z "${GITHUB_ACTIONS:-}" ] && [ ! -e "/usr/local/$file" ]; then
      echo "Not found: /usr/local/$file"
      echo "Install the Vulkan SDK from https://vulkan.lunarg.com/sdk/home#mac"
      echo "In its installer, tick System Global Installation, and KosmicKrisp if it is listed."
      echo "Then run this again."
      exit 1
    fi
  done
  if ! command -v cmake >/dev/null; then
    if ! command -v brew >/dev/null; then
      echo "Install Homebrew from https://brew.sh, then run this again."
      exit 1
    fi
    brew install cmake
  fi
  slang_system=macos-aarch64
  slang_checksum=e32ec16326f23a1fe707d8006c185497f74e85075645ecf87c628d7d7b1f362f
else
  # Ubuntu drops old versions, but the stored test pictures need this exact driver.
  echo "deb [signed-by=/usr/share/keyrings/ubuntu-archive-keyring.gpg]" \
    "https://snapshot.ubuntu.com/ubuntu/20261229T000000Z noble-updates main" |
    sudo tee /etc/apt/sources.list.d/groundwork-graphics-driver.list >/dev/null
  sudo apt-get update
  sudo apt-get install -y --no-install-recommends --allow-downgrades \
    libvulkan1 mesa-vulkan-drivers=25.2.8-0ubuntu0.24.04.5 vulkan-validationlayers \
    build-essential cmake libxcursor-dev libxext-dev libxfixes-dev \
    libxi-dev libxrandr-dev libxss-dev libxtst-dev \
    openbox wmctrl xdotool xvfb
  slang_system=linux-x86_64
  slang_checksum=3f44ec49175057f46ec4391d632c0ee32088e44c84b621694f744684cf39bafc
fi

slang_version=2026.24.2
if [ "$(.slang/bin/slangc -v 2>&1)" != "$slang_version" ]; then
  rm -rf .slang
  mkdir .slang
  curl --proto '=https' --tlsv1.2 -sSfL -o .slang/download.tar.gz \
    "https://github.com/shader-slang/slang/releases/download/v$slang_version/slang-$slang_version-$slang_system.tar.gz"
  echo "$slang_checksum  .slang/download.tar.gz" | shasum -a 256 -c -
  tar -xzmf .slang/download.tar.gz -C .slang
  rm .slang/download.tar.gz
fi

if ! command -v cargo >/dev/null; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
fi
