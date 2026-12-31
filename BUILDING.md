# Building Stage

- The window is `gpui-ce` 0.3. The text boxes are `gpui_ce_elements` 0.3.
- The model runs through `llama-cpp-2` 0.1.161, which supports Muse. The libraries have compiled with CUDA on Windows.
- To build on Windows with CUDA: set `CMAKE_GENERATOR` to `Ninja`, put CUDA's `lib\x64` folder on `LIB`, and set `CMAKE_PROJECT_INCLUDE_BEFORE` to the full path of `cmake/stage-llama.cmake`.
- It needs Rust 1.101 or newer, for `trim-paths`. That takes private folder names out of the Rust part of the program. `cmake/stage-llama.cmake` takes them out of the llama.cpp part.

## Muse

- Its prompt format is inside the model file, and it accepts system messages partway through.
- Each message is `<|start|>role<|message|>words<|eot|>`.
- It has to think before it speaks. Opening the reply with `<|start|>assistant to=user<|message|>` does skip its thinking, but then 4 of 16 five-turn scenes got stuck repeating a line. Opening it with `<|start|>assistant` and asking for `Reasoning strength: 8.` got none of 16 stuck. On the RTX 5090, with room on the card, the first word came between 2 and 9 seconds after the turn was sent.
- Its thoughts come under `to=self`, end with `<|eom|>`, and are never shown or saved. The character's words come under `to=user`, and end with `<|eot|>`.
- llama.cpp does not count `<|start|>` and `<|message|>` as control tokens, so Stage goes by their text.
- Some copies name their tokenizer `inkling2`, which `llama-cpp-2` 0.1.161 does not know. It is `llama4`'s word pattern, so Stage loads those copies as `llama4`. Ordinary English words come out the same. Some words in Hindi, Thai, Khmer and Arabic may not.
- The last thing it reads before it answers weighs the most, so that is where Stage says who decides. All of these were counted with somebody else judging the answers, who did not know which wording was which.
  - It used to say "go straight to what comes of" what the player did. A wary lighthouse keeper, asked for a bed, gave it at once in 7 of 8 answers and never held out. Now, with no dice, it says that somebody wary asks who this is, or says no, long before they say yes. She held out in 10 of 12. The same keeper, glad of company, said yes in 8 of 10.
  - Asking for caution while the dice were rolled made the character ignore the dice. So when they are rolled it says something else, which is to show it turning out the way the dice settled it.
  - It used to speak for the player in 8 of 30 replies. The last word now begins "In this reply, only other people speak", and with no dice it did so in none of 30.
- Samplers from its model card: temperature 1.0, top-p 0.95, top-k 64, min-p 0.
- Set `swa_full` to false, so its sliding window saves memory.

## The graphics card

- The 26 GB copy of Muse takes about 25,000 MiB of the card once it is loaded with room for a story of 65,536 tokens: 23,654 for Muse, 920 for the story and 128 for reading.
- When the card is too full, Windows moves parts of Muse in and out of it all the time. On a card with 26,000 MiB free, 385 MiB made the difference between 200 letters a second and no first word in 20 seconds. The sign of it is the traffic to the card, in `nvidia-smi dmon -s t`: about 450 MB a second when Muse fits, and over 15,000 when it does not.
- So Stage reads 128 tokens at a time. Reading 512 at a time takes 385 MiB more.
- The free memory that llama.cpp gives for the card is not what is really free. It said 30,954 MiB when `nvidia-smi` said 26,088.
- Load the model with `use_mmap` off. With it on, Windows kept the model file in the computer's own memory after it had been copied to the card, and a computer with 32 GB had 239 MB left. With it off, it had 8,700 MB left. Muse loaded in 10 seconds, where before it had still been loading after 37.

## Things to keep

- Only read again what changed in the prompt since the last turn. The sliding window cannot be wound back, so Stage keeps a snapshot of the model's place at the end of the story, and returns to it after each reply. That is also what takes the vibe and the direction out.
- Stop works while the prompt is being read, not only while the reply is being written.
- Write a story's new file fully before it replaces the old one.
- Only one Stage is open at a time. It holds a lock on `stage.lock` until it closes.
- Before Stage closes, it asks whether the last save worked. If it did not, or if the model is still remembering a story, it stays open once and says so.
- Before Stage ends, it stops the model and waits for it to come off the graphics card. When it did not wait, the NVIDIA driver crashed.
- Every order to load a model has its own identity, so that news about the last one is never taken for news about this one.
- Enter sends from the two boxes at the bottom, and Shift+Enter starts a new line in them.
- Give a box of text a minimum width as well as a width. The text box in `gpui_ce_elements` 0.3 keeps the last measurement it was asked for, and one of them breaks the words at every space.
- Stories are saved outside this repository.
