# Stage

## Why it exists

Jake plays text adventures with a local model. In SillyTavern, the character went along with absolutely everything, which made it useless for an adventure. That is the only reason this app exists.

In his words: "it's more like directing your own movie while playing."

## The example

An angry goblin leader. In other apps, Jake says one thing to him and he jumps straight into action. Here he stands his ground, scowls and stays wary of Jake unless Jake makes a move, and they can have multiple exchanges.

## The core things

**The vibe.** How the character is. It is continual: it stays on, every turn, until Jake changes it.

**Direction.** Beside the You box, for what Jake says and does, is the Direction box, for the instructions of what the character will do. It has a padlock. Unlocked, the direction is for one turn and then clears. Locked, it stays for every turn until Jake unlocks it. In SillyTavern, Jake had to write this inside his own message.

**The model selector.** It is built in, and the path to the model is chosen there.

**The layout.** Similar to Moescape's.

**The dice.** In a World War I story, everything Jake tried was 100% successful, which spoiled it. With the dice switched on, Stage rolls one each time he says something, and the character has to play it: what he tries can go badly wrong, fail, half work, cost him, work, or go better than it should. The roll is made by Stage and never by the model, and it shows on his message. Switched off, nothing is rolled.

**The world.** A card for each person or place, with their name and anything else they are called. The first sentence of every card is always given to the model, so that it can bring somebody in by itself. The whole card is given only when one of its names is in the last four messages or in the direction. Remember this story has the model write down what everybody now knows and remembers. What a card said before is kept, and can be put back.

**The picture.** One behind each story, as Moescape has it. A picture that is added is copied into Stage's own folder.

**The shelf.** The Story button opens it. Every story has its own file, and Stage opens on the one played last. A new story starts with the character, the vibe, the world and the picture that were there, so people remember the player from one story to the next.

## How it reaches the model

Each turn is put together in this order:

1. The system prompt and the character.
2. The story so far, ending with what Jake just said.
3. The world: the first sentence of every card, and the whole card of everybody in the scene.
4. The vibe, as its own system message.
5. The direction, if there is one, as its own system message.
6. How the dice fell, if they are switched on, as its own system message.
7. A reminder to leave the player's own words to the player.
8. The start of the character's reply, left open for the model to carry on.

Everything after the story is put in fresh every turn and never saved into the story. When the vibe changes, the old one is gone completely.

## What it is made with

Rust and GPUI. The model runs inside the app, and Muse is the first one.

## Building it

Jake says what Stage is and what it must be. On 26 December 2026 he said that any cool features may be built.
