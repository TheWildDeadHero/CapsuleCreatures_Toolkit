# ProjectJasper: CapsuleCreatures Studio as a native Haiku application.
#
# The core, the command line and the tests build anywhere; the application needs Haiku's Interface Kit, so it is built
# on Haiku (or with a Haiku cross-compiler) only.
cmake_minimum_required(VERSION 3.20)
project(Jasper LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

if(NOT CMAKE_BUILD_TYPE)
   set(CMAKE_BUILD_TYPE Release)
endif()

add_compile_options(-Wall -Wextra -Wshadow)

# GCC 13 warns about every reference returned by a function that also takes a temporary text.
if(CMAKE_CXX_COMPILER_ID STREQUAL "GNU" AND CMAKE_CXX_COMPILER_VERSION VERSION_GREATER_EQUAL 13)
   add_compile_options($<$<COMPILE_LANGUAGE:CXX>:-Wno-dangling-reference>)
endif()

option(JASPER_WARNINGS_AS_ERRORS "Stop at compiler warnings" OFF)

if(JASPER_WARNINGS_AS_ERRORS)
   add_compile_options(-Werror)
endif()

find_package(ZLIB REQUIRED)

# The neutral battle that new battle data starts as is part of the program.
set(JASPER_BLANK ${CMAKE_CURRENT_SOURCE_DIR}/../editor/capsule_studio/templates/blank)

foreach(PART battle structure ruleset template)
   string(TOUPPER ${PART} PART_NAME)
   file(READ ${JASPER_BLANK}/${PART}.json JASPER_BLANK_${PART_NAME})
   set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS ${JASPER_BLANK}/${PART}.json)
endforeach()

configure_file(cmake/blank_battle.cpp.in ${CMAKE_CURRENT_BINARY_DIR}/blank_battle.cpp @ONLY)

# So are the Python programs that ask a game's plugins and start the Python editor.
foreach(SCRIPT plugin_host tool_starter)
   string(TOUPPER JASPER_${SCRIPT} SCRIPT_NAME)
   set(SCRIPT_FILE ${CMAKE_CURRENT_SOURCE_DIR}/src/core/plugins/${SCRIPT}.py)
   file(READ ${SCRIPT_FILE} ${SCRIPT_NAME})
   set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS ${SCRIPT_FILE})
endforeach()

configure_file(cmake/plugin_scripts.cpp.in ${CMAKE_CURRENT_BINARY_DIR}/plugin_scripts.cpp @ONLY)

file(GLOB_RECURSE JASPER_CORE_SOURCES CONFIGURE_DEPENDS src/core/*.cpp)
add_library(jasper_core STATIC ${JASPER_CORE_SOURCES} ${CMAKE_CURRENT_BINARY_DIR}/blank_battle.cpp
   ${CMAKE_CURRENT_BINARY_DIR}/plugin_scripts.cpp)
target_include_directories(jasper_core PUBLIC src/core)
target_link_libraries(jasper_core PUBLIC ZLIB::ZLIB)

file(GLOB JASPER_CLI_SOURCES CONFIGURE_DEPENDS src/cli/*.cpp)
add_executable(jasper ${JASPER_CLI_SOURCES})
target_link_libraries(jasper PRIVATE jasper_core)

enable_testing()
file(GLOB JASPER_TEST_SOURCES CONFIGURE_DEPENDS tests/core/*.cpp)
add_executable(jasper_tests ${JASPER_TEST_SOURCES})
target_link_libraries(jasper_tests PRIVATE jasper_core)
target_compile_definitions(jasper_tests PRIVATE
   JASPER_STUDIO_FOLDER="${CMAKE_CURRENT_SOURCE_DIR}/../editor/capsule_studio")
add_test(NAME core COMMAND jasper_tests)

# Answers the comparisons with the Python editor (tests/parity).
file(GLOB JASPER_PROBE_SOURCES CONFIGURE_DEPENDS tests/probe/*.cpp)
add_executable(jasper_probe ${JASPER_PROBE_SOURCES})
target_link_libraries(jasper_probe PRIVATE jasper_core)

# The application, on Haiku.
if(HAIKU)
   file(GLOB_RECURSE JASPER_APP_SOURCES CONFIGURE_DEPENDS src/app/*.cpp)
   add_executable(ProjectJasper ${JASPER_APP_SOURCES})
   target_include_directories(ProjectJasper PRIVATE src/app)
   target_link_libraries(ProjectJasper PRIVATE jasper_core be media tracker translation)

   # What the program needs besides itself goes into a folder beside it.
   set(JASPER_STUDIO ${CMAKE_CURRENT_SOURCE_DIR}/../editor/capsule_studio)

   foreach(FOLDER templates starter_scene)
      add_custom_command(TARGET ProjectJasper POST_BUILD
         COMMAND ${CMAKE_COMMAND} -E copy_directory ${JASPER_STUDIO}/${FOLDER} $<TARGET_FILE_DIR:ProjectJasper>/data/${FOLDER}
         VERBATIM)
   endforeach()

   # Haiku's resource tools are missing where the application is only cross-compiled as a check.
   find_program(HAIKU_RC rc)
   find_program(HAIKU_XRES xres)
   find_program(HAIKU_MIMESET mimeset)

   if(HAIKU_RC AND HAIKU_XRES AND HAIKU_MIMESET)
      set(JASPER_RESOURCES ${CMAKE_CURRENT_BINARY_DIR}/ProjectJasper.rsrc)
      add_custom_command(TARGET ProjectJasper POST_BUILD
         COMMAND ${HAIKU_RC} -I ${CMAKE_CURRENT_SOURCE_DIR}/src/app -o ${JASPER_RESOURCES} ${CMAKE_CURRENT_SOURCE_DIR}/src/app/ProjectJasper.rdef
         COMMAND ${HAIKU_XRES} -o $<TARGET_FILE:ProjectJasper> ${JASPER_RESOURCES}
         COMMAND ${HAIKU_MIMESET} -f $<TARGET_FILE:ProjectJasper>
         VERBATIM)
   endif()
endif()
