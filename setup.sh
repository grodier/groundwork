#!/usr/bin/env bash
set -euo pipefail

if [ "$(uname)" = Darwin ]; then
  for file in \
    lib/libvulkan.dylib \
    share/vulkan/explicit_layer.d/VkLayer_khronos_validation.json \
    share/vulkan/icd.d/libkosmickrisp_icd.json; do
    if [ ! -e "/usr/local/$file" ]; then
      echo "Not found: /usr/local/$file"
      echo "Install the Vulkan SDK from https://vulkan.lunarg.com/sdk/home#mac"
      echo "In its installer, tick System Global Installation, and KosmicKrisp if it is listed."
      echo "Then run this again."
      exit 1
    fi
  done
else
  sudo apt-get update
  sudo apt-get install -y --no-install-recommends \
    libvulkan1 mesa-vulkan-drivers vulkan-validationlayers
fi

if ! command -v cargo >/dev/null; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
fi
