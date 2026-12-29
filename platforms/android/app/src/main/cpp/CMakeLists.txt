cmake_minimum_required(VERSION 3.22.1)
project(meng_host LANGUAGES CXX)

if(NOT MENG_RUST_LIBRARY)
    message(FATAL_ERROR "MENG_RUST_LIBRARY must point to libmeng_android.so")
endif()
if(NOT EXISTS "${MENG_RUST_LIBRARY}")
    message(FATAL_ERROR "Rust library not found: ${MENG_RUST_LIBRARY}")
endif()

add_library(meng_host SHARED meng_host.cpp)
target_compile_features(meng_host PRIVATE cxx_std_17)

add_library(meng_rust SHARED IMPORTED)
set_target_properties(meng_rust PROPERTIES IMPORTED_LOCATION "${MENG_RUST_LIBRARY}")
target_link_libraries(meng_host PRIVATE meng_rust)

# Both shared libraries are packaged in the same APK jniLibs directory.
set_target_properties(meng_host PROPERTIES
    BUILD_RPATH "\$ORIGIN"
    INSTALL_RPATH "\$ORIGIN"
)
