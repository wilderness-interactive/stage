# Building Stage

- The window is `gpui-ce` 0.3. The text boxes are `gpui_ce_elements` 0.3.
- The model runs through `llama-cpp-2` 0.1.161, which supports Muse. The libraries have compiled with CUDA on Windows.
- To build on Windows with CUDA: set `CMAKE_GENERATOR` to `Ninja`, put CUDA's `lib\x64` folder on `LIB`, and set `CMAKE_PROJECT_INCLUDE_BEFORE` to the full path of `cmake/stage-llama.cmake`.
- It needs Rust 1.101 or newer, for `trim-paths`. That takes private folder names out of the Rust part of the program. `cmake/stage-llama.cmake` takes them out of the llama.cpp part.

## Muse

- Its prompt format is inside the model file, and it accepts system messages partway through.
- Each message is `<|start|>role<|message|>words<|eot|>`.
- It has to think before it speaks. Opening the reply with `<|start|>assistant to=user<|message|>` does skip its thinking, but then 4 of 16 five-turn scenes got stuck repeating a line. Opening it with `<|start|>assistant` and asking for `Reasoning strength: 8.` got none of 16 stuck, for about half a second more a reply.
- Its thoughts come under `to=self`, end with `<|eom|>`, and are never shown or saved. The character's words come under `to=user`, and end with `<|eot|>`.
- llama.cpp does not count `<|start|>` and `<|message|>` as control tokens, so Stage goes by their text.
- Some copies name their tokenizer `inkling2`, which `llama-cpp-2` 0.1.161 does not know. It is `llama4`'s word pattern, so Stage loads those copies as `llama4`. Ordinary English words come out the same. Some words in Hindi, Thai, Khmer and Arabic may not.
- Samplers from its model card: temperature 1.0, top-p 0.95, top-k 64, min-p 0.
- Set `swa_full` to false, so its sliding window saves memory.

## Things to keep

- Only read again what changed in the prompt since the last turn. The sliding window cannot be wound back, so Stage keeps a snapshot of the model's place at the end of the story, and returns to it after each reply. That is also what takes the vibe and the direction out.
- Stop works while the prompt is being read, not only while the reply is being written.
- Write a story's new file fully before it replaces the old one.
- Stories are saved outside this repository.
