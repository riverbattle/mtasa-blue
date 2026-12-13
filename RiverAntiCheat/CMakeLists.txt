# River AntiCheat - CMakeLists.txt
# Fase 2: Core e infraestrutura. Gera o executavel RiverAC. Sem dependencia externa ainda
# (OpenCV, ONNX e WinHTTP entram nas fases que precisam deles).
cmake_minimum_required(VERSION 3.20)

project(RiverAntiCheat LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

# Todos os .cpp do projeto.
file(GLOB_RECURSE RIVER_AC_SOURCES CONFIGURE_DEPENDS
    "${CMAKE_SOURCE_DIR}/src/*.cpp"
)

add_executable(RiverAC ${RIVER_AC_SOURCES})

# A raiz de include e src/, para os #include "Core/..." funcionarem.
target_include_directories(RiverAC PRIVATE "${CMAKE_SOURCE_DIR}/src")

if (MSVC)
    target_compile_options(RiverAC PRIVATE /W4 /permissive-)
    # Nome do executavel final.
    set_target_properties(RiverAC PROPERTIES OUTPUT_NAME "RiverAC")
else()
    target_compile_options(RiverAC PRIVATE -Wall -Wextra)
endif()

# Bibliotecas do Windows usadas pela deteccao (janelas) e pelo envio ao site (WinHTTP).
if (WIN32)
    target_link_libraries(RiverAC PRIVATE winhttp user32)
endif()

# Copia a config de exemplo para junto do binario, para rodar na primeira vez.
add_custom_command(TARGET RiverAC POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different
        "${CMAKE_SOURCE_DIR}/Config/anticheat.example.json"
        "$<TARGET_FILE_DIR:RiverAC>/anticheat.json"
)
