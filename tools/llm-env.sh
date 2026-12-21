# Source before building anything with barley-llm (the crate, the app):
#   . tools/llm-env.sh
# llama.cpp needs cmake and libclang. Where the system has neither, the
# Android SDK's cmake and the NDK's libclang serve (D4: barley-llm's C++).
sdk="${ANDROID_HOME:-$HOME/Android/Sdk}"
if ! command -v cmake >/dev/null 2>&1 && [ -d "$sdk/cmake" ]; then
  PATH="$(ls -d "$sdk"/cmake/* | sort -V | tail -1)/bin:$PATH"
  export PATH
fi
if [ -z "${LIBCLANG_PATH:-}" ] && ! ldconfig -p 2>/dev/null | grep -q 'libclang[-.0-9]*\.so'; then
  ndk="$(ls -d "$sdk"/ndk/* 2>/dev/null | sort -V | tail -1)"
  if [ -n "$ndk" ]; then
    llvm="$ndk/toolchains/llvm/prebuilt/linux-x86_64"
    export LIBCLANG_PATH="$llvm/lib"
    export BINDGEN_EXTRA_CLANG_ARGS="-I$(ls -d "$llvm"/lib/clang/*/include)"
  fi
fi
