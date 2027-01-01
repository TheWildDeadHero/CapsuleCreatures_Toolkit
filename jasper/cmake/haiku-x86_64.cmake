# Builds for 64-bit Haiku with a cross-compiler: cmake --toolchain cmake/haiku-x86_64.cmake -DHAIKU_CROSS=FOLDER
#
# HAIKU_CROSS (or the environment's variable of that name) is the folder the cross-compiler was installed to.
if(NOT HAIKU_CROSS)
   set(HAIKU_CROSS "$ENV{HAIKU_CROSS}")
endif()

set(CMAKE_TRY_COMPILE_PLATFORM_VARIABLES HAIKU_CROSS)
set(CMAKE_SYSTEM_NAME Haiku)
set(CMAKE_SYSTEM_PROCESSOR x86_64)
set(CMAKE_CXX_COMPILER "${HAIKU_CROSS}/bin/x86_64-unknown-haiku-g++")
set(CMAKE_SYSROOT "${HAIKU_CROSS}/sysroot")
set(CMAKE_FIND_ROOT_PATH "${HAIKU_CROSS}/sysroot/boot/system" "${HAIKU_CROSS}/sysroot/boot/system/develop")
set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_LIBRARY ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_INCLUDE ONLY)
