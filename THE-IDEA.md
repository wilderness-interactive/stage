# Stage

## Why it exists

Jake plays text adventures with a local model. In SillyTavern, the character went along with absolutely everything, which made it useless for an adventure. That is the only reason this app exists.

In his words: "it's more like directing your own movie while playing."

## The example

An angry goblin leader. In other apps, Jake says one thing to him and he jumps straight into action. Here he stands his ground, scowls and stays wary of Jake unless Jake makes a move, and they can have multiple exchanges.

## The core things

**The vibe.** How the character is. It is continual: it stays on, every turn, until Jake changes it.

**The box with the lock.** Beside the box for what Jake says and does, there is a second box for the instructions of what the character will do. Unlocked, the instructions are for one turn and then clear. Locked, they stay for every turn until Jake unlocks it. In SillyTavern, Jake had to write these inside his own message.

## How it reaches the model

Each turn is put together in this order:

1. The system prompt and the character.
2. The story so far, ending with what Jake just said.
3. The vibe, as its own system message.
4. The instructions from the box, if there are any, as their own system message.
5. The start of the character's reply, left open for the model to carry on.

The vibe and the instructions are put in fresh every turn and never saved into the story. When the vibe changes, the old one is gone completely.

## What it is made with

Rust and GPUI. The model runs inside the app, and Muse is the first one.

## Building it

Only what Jake has asked for goes in. An idea from a model is put to him first, and is not written here or built until he says yes.
