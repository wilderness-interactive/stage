# Building Stage

- The window is `gpui-ce` 0.3. The text boxes are `gpui_ce_elements` 0.3.
- The model runs through `llama-cpp-2` 0.1.161, which supports Muse. The libraries have compiled with CUDA on Windows.
- To build on Windows with CUDA: set `CMAKE_GENERATOR` to `Ninja`, put CUDA's `lib\x64` folder on `LIB`, and set `CMAKE_PROJECT_INCLUDE_BEFORE` to the full path of `cmake/stage-llama.cmake`.

## Muse

- Its prompt format is inside the model file, and it accepts system messages partway through.
- Each message is `<|start|>role<|message|>words<|eot|>`.
- Opening the reply with `<|start|>assistant to=user<|message|>` should skip its thinking. Not tried yet.
- Samplers from its model card: temperature 1.0, top-p 0.95, top-k 64, min-p 0.
- Set `swa_full` to false, so its sliding window saves memory.

## Things to keep

- Only read again what changed in the prompt since the last turn.
- Stop works while the prompt is being read, not only while the reply is being written.
- Write a story's new file fully before it replaces the old one.
- Stories are saved outside this repository.
