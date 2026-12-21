#!/bin/sh
# Build the spike for this computer, or for Android (`build.sh android`,
# arm64; `build.sh android-x86_64` for the emulator), with the SDK's CMake
# and the NDK's clang (also for bindgen's libclang).
# `build.sh android-vulkan`: arm64 with llama.cpp's Vulkan backend, into
# target/vulkan/. It needs Khronos's Vulkan-Headers (for vulkan.hpp) and
# SPIRV-Headers unpacked under data/sources/vulkan/ (VULKAN_HEADERS and
# SPIRV_HEADERS override), and the NDK's glslc.
set -e
sdk="${ANDROID_HOME:-$HOME/Android/Sdk}"
ndk="$(ls -d "$sdk"/ndk/* | sort -V | tail -1)"
llvm="$ndk/toolchains/llvm/prebuilt/linux-x86_64"
export PATH="$(ls -d "$sdk"/cmake/* | sort -V | tail -1)/bin:$PATH"
export LIBCLANG_PATH="$llvm/lib"
export BINDGEN_EXTRA_CLANG_ARGS="-I$(ls -d "$llvm"/lib/clang/*/include)"
cd "$(dirname "$0")"
case "${1:-host}" in
host)
  cargo build --release ;;
android|android-x86_64|android-vulkan)
  features=static-stdcxx
  if [ "$1" = android-vulkan ]; then
    src="$(cd .. && pwd)/data/sources/vulkan"
    # the include paths go on compiler lines unquoted, and llama.cpp's
    # shader generator build splits its own path at spaces: link the headers
    # from, and build in, a folder whose path has none
    links="${XDG_CACHE_HOME:-$HOME/.cache}/ai-spike-vulkan"
    mkdir -p "$links"
    ln -sfn "${VULKAN_HEADERS:-$src/vulkan-headers}/include" "$links/vulkan-include"
    ln -sfn "${SPIRV_HEADERS:-$src/spirv-headers}/include" "$links/spirv-include"
    ln -sfn "$(pwd)/vulkan" "$links/spirv-config"
    export VULKAN_INCLUDE_DIR="$links/vulkan-include"
    export SPIRV_HEADERS_INCLUDE_DIR="$links/spirv-include"
    export SPIRV_HEADERS_DIR="$links/spirv-config"
    export VULKAN_GLSLC="$ndk/shader-tools/linux-x86_64/glslc"
    export CARGO_TARGET_DIR="$links/target"
    features="$features,vulkan"
  fi
  if [ "$1" != android-x86_64 ]; then
    t=aarch64-linux-android
    # The Pixel 8a's cores (Tensor G3: Cortex-X3, A715, A510) have the
    # dot-product and int8 matrix instructions llama.cpp's fast paths use;
    # without this it builds for plain armv8-a. (The app would build
    # several variants and pick at run time: GGML_CPU_ALL_VARIANTS.)
    export GGML_CPU_ARM_ARCH="${GGML_CPU_ARM_ARCH:-armv8.6-a+dotprod+i8mm}"
  else
    t=x86_64-linux-android
  fi
  api=28
  export ANDROID_NDK="$ndk" ANDROID_API_LEVEL=$api
  tu=$(echo $t | tr a-z- A-Z_)
  tl=$(echo $t | tr - _)
  export "CC_$tl=$llvm/bin/$t$api-clang" "CXX_$tl=$llvm/bin/$t$api-clang++" "AR_$tl=$llvm/bin/llvm-ar"
  export "CARGO_TARGET_${tu}_LINKER=$llvm/bin/$t$api-clang"
  # (bindgen for the target: its headers)
  export BINDGEN_EXTRA_CLANG_ARGS="$BINDGEN_EXTRA_CLANG_ARGS --sysroot=$llvm/sysroot --target=$t$api"
  cargo build --release --target $t --features "$features"
  if [ "$1" = android-vulkan ]; then
    mkdir -p target/vulkan/$t/release
    cp "$CARGO_TARGET_DIR/$t/release/ai-spike" target/vulkan/$t/release/ai-spike
    echo "built target/vulkan/$t/release/ai-spike"
  fi ;;
*)
  echo "build.sh [host|android|android-x86_64|android-vulkan]" >&2; exit 2 ;;
esac
