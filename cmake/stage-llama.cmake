set(CMAKE_CUDA_ARCHITECTURES "native" CACHE STRING "Build CUDA kernels for this GPU" FORCE)

# Cargo's trim-paths covers Rust only. This takes the folder llama.cpp was built in out of its own error messages.
if(CMAKE_SOURCE_DIR STREQUAL CMAKE_CURRENT_SOURCE_DIR)
    file(TO_NATIVE_PATH "${CMAKE_SOURCE_DIR}/" LLAMA_FOLDER)
    add_compile_options(
        "$<$<COMPILE_LANGUAGE:C,CXX>:/d1trimfile:${LLAMA_FOLDER}>"
        "$<$<COMPILE_LANGUAGE:CUDA>:-Xcompiler=/d1trimfile:${LLAMA_FOLDER}>"
    )
endif()
