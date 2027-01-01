set(CMAKE_SYSTEM_NAME Linux)
set(CMAKE_SYSTEM_PROCESSOR aarch64)

if(NOT DEFINED CMAKE_C_COMPILER)
    set(CMAKE_C_COMPILER aarch64-linux-gnu-gcc CACHE FILEPATH "ARM64 Linux C compiler")
endif()

if(NOT DEFINED CMAKE_CXX_COMPILER)
    set(CMAKE_CXX_COMPILER aarch64-linux-gnu-g++ CACHE FILEPATH "ARM64 Linux C++ compiler")
endif()

if(DEFINED ENV{GUITARFX_LINUX_SYSROOT} AND NOT "$ENV{GUITARFX_LINUX_SYSROOT}" STREQUAL "")
    set(CMAKE_SYSROOT "$ENV{GUITARFX_LINUX_SYSROOT}" CACHE PATH "Linux target sysroot")
    list(APPEND CMAKE_FIND_ROOT_PATH "$ENV{GUITARFX_LINUX_SYSROOT}")
endif()

if(DEFINED ENV{GUITARFX_LINUX_PKG_CONFIG_SYSROOT_DIR} AND NOT "$ENV{GUITARFX_LINUX_PKG_CONFIG_SYSROOT_DIR}" STREQUAL "")
    set(ENV{PKG_CONFIG_SYSROOT_DIR} "$ENV{GUITARFX_LINUX_PKG_CONFIG_SYSROOT_DIR}")
endif()

if(DEFINED ENV{GUITARFX_LINUX_PKG_CONFIG_LIBDIR} AND NOT "$ENV{GUITARFX_LINUX_PKG_CONFIG_LIBDIR}" STREQUAL "")
    set(ENV{PKG_CONFIG_LIBDIR} "$ENV{GUITARFX_LINUX_PKG_CONFIG_LIBDIR}")
endif()

find_program(GUITARFX_ARM64_PKG_CONFIG_EXECUTABLE
    NAMES aarch64-linux-gnu-pkg-config pkg-config)

if(GUITARFX_ARM64_PKG_CONFIG_EXECUTABLE)
    set(PKG_CONFIG_EXECUTABLE "${GUITARFX_ARM64_PKG_CONFIG_EXECUTABLE}" CACHE FILEPATH "pkg-config for ARM64 Linux" FORCE)
endif()

# Plain pkg-config describes the host's libraries: given to the aarch64-linux-gnu compiler, it adds the
# host's include folders, and the build fails far from the cause. Unless told where the target's
# .pc files are, look only in the target's multiarch ones (Debian and Ubuntu: apt install
# libx11-dev:arm64 and the rest), so a missing package stops the configure step instead.
# JUCE clears PKG_CONFIG_LIBDIR before it builds juceaide for the host.
if(NOT DEFINED ENV{PKG_CONFIG_LIBDIR} AND NOT GUITARFX_ARM64_PKG_CONFIG_EXECUTABLE MATCHES "aarch64-linux-gnu-pkg-config$")
    set(_guitarfx_pc_root "${CMAKE_SYSROOT}")
    set(_guitarfx_pc_libdir "${_guitarfx_pc_root}/usr/lib/aarch64-linux-gnu/pkgconfig:${_guitarfx_pc_root}/usr/share/pkgconfig")
    if(_guitarfx_pc_root)
        string(APPEND _guitarfx_pc_libdir ":${_guitarfx_pc_root}/usr/lib/pkgconfig")
        if(NOT DEFINED ENV{PKG_CONFIG_SYSROOT_DIR})
            set(ENV{PKG_CONFIG_SYSROOT_DIR} "${_guitarfx_pc_root}")
        endif()
    endif()
    set(ENV{PKG_CONFIG_LIBDIR} "${_guitarfx_pc_libdir}")
    unset(ENV{PKG_CONFIG_PATH})
    unset(_guitarfx_pc_root)
    unset(_guitarfx_pc_libdir)
endif()

set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_LIBRARY ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_INCLUDE ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE ONLY)