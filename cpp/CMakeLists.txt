cmake_minimum_required(VERSION 3.24)
project(cube LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
if(NOT CMAKE_BUILD_TYPE)
    set(CMAKE_BUILD_TYPE Debug)  # Debug turns on Vulkan validation.
endif()

find_package(Vulkan REQUIRED)
find_package(SDL3 CONFIG REQUIRED)
find_program(SLANGC slangc HINTS $ENV{VULKAN_SDK}/bin REQUIRED)

set(SHADER ${CMAKE_CURRENT_SOURCE_DIR}/../shared/cube.slang)
set(SPIRV ${CMAKE_CURRENT_BINARY_DIR}/cube.spv)
add_custom_command(
    OUTPUT ${SPIRV}
    COMMAND ${SLANGC} ${SHADER} -target spirv -fvk-use-entrypoint-name -o ${SPIRV}
    DEPENDS ${SHADER}
    VERBATIM)
add_custom_target(shaders DEPENDS ${SPIRV})

add_executable(cube main.cpp)
add_dependencies(cube shaders)
target_link_libraries(cube PRIVATE Vulkan::Vulkan SDL3::SDL3)
target_compile_options(cube PRIVATE -Wall -Wextra -Wno-missing-field-initializers)
