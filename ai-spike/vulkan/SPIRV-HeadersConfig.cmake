# A stand-in for the SPIRV-Headers package config, so the Android Vulkan
# build (build.sh android-vulkan) can use the headers as unpacked, without
# running their CMake. The headers come from SPIRV_HEADERS_INCLUDE_DIR.
if(NOT TARGET SPIRV-Headers::SPIRV-Headers)
  add_library(SPIRV-Headers::SPIRV-Headers INTERFACE IMPORTED)
  set_target_properties(SPIRV-Headers::SPIRV-Headers PROPERTIES
    INTERFACE_INCLUDE_DIRECTORIES "$ENV{SPIRV_HEADERS_INCLUDE_DIR}")
endif()
set(SPIRV-Headers_FOUND TRUE)
