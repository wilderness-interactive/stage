# Stage

Text adventures with a character who doesn't just go along with you.

![Stage, open on a lighthouse at night. Morwenna is on the step: "Ferry's gone. There's not another till Thursday. So you'd best have a good reason."](pictures/stage.jpg)

Stage runs a language model on your own computer and gives it one character, or a whole world, to play. It's for anybody who's tried this elsewhere and found that everyone agreed with everything they did.

> "Stay on the pier, lad. That's the hand you'll be givin' me."
>
> *Morwenna, who keeps the lighthouse, when offered a hand*

## What's in it

**The vibe.** How the character is: wary, tired, glad of the company and not saying so. It holds every turn until you change it, and then the old one is gone completely.

**Direction.** Beside the box for what you say is a box for what the character does next. "She notices the lamp has gone out." It's for one turn, unless you lock the padlock.

**The dice.** Switch them on and Stage rolls for you every time you try something, and the character has to play what it rolled. A one goes badly wrong. A four works, at a price. The model never makes the roll, so it can't be nice to you.

**The world.** Write a card for each person and place. The model always knows who they are, and is only given the whole card when their name comes up. Press **Remember this story**, and it writes down what everybody now knows about you. Start a new story, and they still do.

> "Well. If it isn't the pastry man."
>
> *Mrs. Bell, the day after somebody walked into her kitchen and threw her pie in the air*

**A picture behind each story.** Any one you like.

**The shelf.** Every story is kept in its own file on your computer, and saved as you type. **Copy this story** puts everything that was said on your clipboard, to keep or to send to somebody.

It's more like directing your own movie while playing.

## What you need

- Windows, and an NVIDIA graphics card. It was made on an RTX 5090 with 32 GB of memory. Muse needs about 26 GB of that free. If the answers come very slowly, the card is too full, so close something else that uses it.
- A Muse Glimmer 1.5 model as a `.gguf` file. Stage writes its prompts in Muse's own format, so other models won't play properly yet. The copy it was made with is 26 GB.
- To build it: Rust 1.101 or newer, CUDA, CMake, Ninja, and the Visual Studio C++ build tools.

## Building it

In PowerShell, from this folder:

```powershell
$env:CMAKE_GENERATOR = 'Ninja'
$env:LIB = "$env:CUDA_PATH\lib\x64;$env:LIB"
$env:CMAKE_PROJECT_INCLUDE_BEFORE = (Resolve-Path 'cmake\stage-llama.cmake').Path
cargo build --release
```

The first build takes about ten minutes, because it builds llama.cpp too. Then open `target\release\stage.exe`, press **Choose a model**, and pick your file. Morwenna is waiting for you on the step. When you want somebody else, press **Story**, then **New story**. Press **Character** and say who they are, press **Vibe** and say how they are, and say hello.

[THE-IDEA.md](THE-IDEA.md) says what Stage is and why. [BUILDING.md](BUILDING.md) has what we learned about Muse on the way.

## Who made it

Jake Arthur Traynor and Claude, at [Wilderness Interactive](https://wildernessinteractive.com), on Christmas night 2026. The lighthouse is [a photograph by evgenit](https://unsplash.com/photos/SHA85I0G8K4) on Unsplash. The window is made with [gpui-ce](https://crates.io/crates/gpui-ce), and the model runs through [llama.cpp](https://github.com/ggml-org/llama.cpp).

It's free to use, change and share under the [Wilderness Interactive Open License](LICENSE). It can't be sold as a product, or as a hosted service.
