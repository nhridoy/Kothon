cmake_minimum_required(VERSION 3.22.1)
project(kothon_ime C)

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)

set(VOICE_CORE_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../../../../../ext/voice-core")
set(PREBUILT_DIR "${CMAKE_CURRENT_SOURCE_DIR}/prebuilt/${ANDROID_ABI}")

add_library(kothon-ime SHARED voice_core_jni.c)
target_include_directories(kothon-ime PRIVATE "${VOICE_CORE_DIR}")
target_link_libraries(kothon-ime PRIVATE "${PREBUILT_DIR}/libvoice_core.a" log)
