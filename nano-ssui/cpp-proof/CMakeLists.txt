cmake_minimum_required(VERSION 3.22)
project(SoundshedSsuiNanoQ VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

get_filename_component(SSUI_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/.." ABSOLUTE)
get_filename_component(REPO_ROOT "${SSUI_ROOT}/.." ABSOLUTE)

# Optional build-time regeneration of C++20 headers from `.ssui.xml` templates + `assets/icons/*.svg`
# when `ssui-compile` is already built in `nano-ssui/target/`.
find_program(SSUI_COMPILER_EXE
    NAMES ssui-compile ssui-compile.exe
    PATHS "${SSUI_ROOT}/target/release" "${SSUI_ROOT}/target/debug"
    NO_DEFAULT_PATH)

file(GLOB SSUI_TEMPLATE_FILES CONFIGURE_DEPENDS "${SSUI_ROOT}/templates/*.ssui.xml")
file(GLOB SSUI_ICON_FILES CONFIGURE_DEPENDS "${SSUI_ROOT}/assets/icons/*.svg")

if(SSUI_COMPILER_EXE)
    add_custom_target(ssui_generate_nanoq
        COMMAND "${SSUI_COMPILER_EXE}"
            --target nanoq
            --input "${SSUI_ROOT}/templates"
            --output "${CMAKE_CURRENT_SOURCE_DIR}/generated"
        DEPENDS ${SSUI_TEMPLATE_FILES} ${SSUI_ICON_FILES}
        COMMENT "Compiling declarative SSUI templates and SVG icons for C++20 Nano Q"
        VERBATIM)
endif()

# Interface library exposing the compiled C++20 Nano Q templates, design tokens, i18n strings,
# SVG icon resources, and shared `core/src/uiclient` ThemeTokens / ThemeControls headers.
add_library(ssui_nanoq_ui INTERFACE)
target_include_directories(ssui_nanoq_ui INTERFACE
    "${CMAKE_CURRENT_SOURCE_DIR}"
    "${REPO_ROOT}/core/src")
target_compile_features(ssui_nanoq_ui INTERFACE cxx_std_20)
if(TARGET ssui_generate_nanoq)
    add_dependencies(ssui_nanoq_ui ssui_generate_nanoq)
endif()

# Verification executable exercising all 84 templates, 644 i18n strings (en + es),
# 147 stylesheet design tokens, 72 compiled SVG icons, and real ThemeTokens/ThemeControls.
add_executable(ssui_nanoq_verify "${CMAKE_CURRENT_SOURCE_DIR}/verify_nanoq_compile.cpp")
target_link_libraries(ssui_nanoq_verify PRIVATE ssui_nanoq_ui)
if(MSVC)
    target_compile_options(ssui_nanoq_verify PRIVATE /W3 /utf-8)
else()
    target_compile_options(ssui_nanoq_verify PRIVATE -Wall -Wextra)
endif()

enable_testing()
add_test(NAME SsuiNanoQVerify COMMAND ssui_nanoq_verify)
