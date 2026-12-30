# Demucs v4 (HTDemucs 6-stem) local C++ inference library (sevagh/demucs.cpp, MIT).
# Built in a directory scope of its own so it is optimised in Debug too (as NAM, FusedWaveNet,
# and PolyNotes are): unoptimised Eigen tensor ops would make stem separation 20-50x slower.

set(_demucs_src "${demucs_cpp_SOURCE_DIR}/src")

add_library(SoundshedGuitarDemucs STATIC
    "${_demucs_src}/crosstransformer.cpp"
    "${_demucs_src}/dsp.cpp"
    "${_demucs_src}/encdec.cpp"
    "${_demucs_src}/layers.cpp"
    "${_demucs_src}/lstm.cpp"
    "${_demucs_src}/model_apply.cpp"
    "${_demucs_src}/model_inference.cpp"
    "${_demucs_src}/model_load.cpp"
)

set_target_properties(SoundshedGuitarDemucs PROPERTIES
    CXX_STANDARD 17
    CXX_STANDARD_REQUIRED ON
    POSITION_INDEPENDENT_CODE ON
    FOLDER "GuitarFX"
)

guitarfx_disable_linux_gnu_unique(SoundshedGuitarDemucs)
guitarfx_apply_release_optimizations(SoundshedGuitarDemucs)

target_include_directories(SoundshedGuitarDemucs SYSTEM PUBLIC
    "${_demucs_src}"
    "${NeuralAmpModelerCore_SOURCE_DIR}/Dependencies/eigen"
)

target_compile_definitions(SoundshedGuitarDemucs PRIVATE
    NOMINMAX
    _USE_MATH_DEFINES
    _CRT_SECURE_NO_WARNINGS
)

# BlockConv.hpp stands in for the library's conv.hpp, which needs four times the memory. It has the same
# include guard, so including it first is enough.
set(_demucs_conv "${CMAKE_CURRENT_LIST_DIR}/BlockConv.hpp")

if(MSVC)
    target_compile_options(SoundshedGuitarDemucs PRIVATE /W0 /bigobj "/FI${_demucs_conv}")
else()
    target_compile_options(SoundshedGuitarDemucs PRIVATE -w "SHELL:-include \"${_demucs_conv}\"")
endif()

if(GUITARFX_OPTIMISE_NAM_IN_DEBUG)
    if(MSVC)
        string(REGEX REPLACE "[/-](RTC[1csu]+|Od|Ob0)( |$)" "" CMAKE_CXX_FLAGS_DEBUG "${CMAKE_CXX_FLAGS_DEBUG}")
        target_compile_options(SoundshedGuitarDemucs PRIVATE $<$<CONFIG:Debug>:/O2> $<$<CONFIG:Debug>:/Ob2>)
    else()
        target_compile_options(SoundshedGuitarDemucs PRIVATE $<$<CONFIG:Debug>:-O2>)
    endif()
endif()
