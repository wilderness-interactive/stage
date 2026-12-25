# Stage

## Why it exists

Jake plays text adventures with a local model. In SillyTavern, the character went along with absolutely everything, which made it useless for an adventure. That is the only reason this app exists.

In his words: "it's more like directing your own movie while playing."

## The goblin

An angry goblin leader is guarding a chest. In other apps, Jake says one thing to him and he jumps straight into action. Here he stands his ground, scowls and stays wary unless Jake makes a move, and the two of them can have multiple exchanges.

A character has a will of his own. He can refuse, argue, bargain, distrust, bluff, walk away, or be won over for a reason.

## The core things

**The vibe.** How the character is right now: wary, amused, grieving, spoiling for a fight. Jake picks it, and it stays until he picks another. The model does not move it along by itself. Vibes are kept in a list, ready to pick from, and Jake can write his own.

**The stance.** The vibe made particular to this character in this scene. It has a status (high or low), a bearing (wary, scowling, holding his ground) and what it holds until (someone draws steel or touches the chest). It is pinned beside the character during play, and Jake can rewrite it at any time.

**The two boxes.** The left box is what Jake says and does. The right box is the direction: what the character does next, told to the model and kept out of the story. Left empty, the character is led by the model.

**The lock.** The direction box has a lock. Unlocked, a direction is for one turn and then clears. Locked, it stays for every turn until Jake unlocks it.

## From Keith Johnstone

Jake likes Keith Johnstone, who wrote *Impro*. Two things of his belong here.

**Status.** Status is something a character does, and it is a see-saw: when one goes up, the other goes down. A goblin playing high keeps still, holds your eye and takes his time answering. He can be shifted by going higher than him, or by going so low that he gets careless.

**Refuse the man, accept the scene.** A character can say no to Jake and still move the story on. This is a standing line that every character gets.

> "Give me the chest."
> "The last man who asked me that is holding the door open." You look back. He is, too.

## How it reaches the model

The steady parts go first: the world, the character, the story so far. The vibe, the stance and the direction go last, nearest to the reply, because that is where they carry the most weight. It also keeps replies quick, because only the end changes between turns.

Each turn is put together in this order:

1. The system prompt and the character.
2. The story so far, ending with what Jake just said.
3. The stance, as its own system message.
4. The direction, if there is one, as its own system message.
5. The start of the character's reply, left open for the model to carry on.

The stance and the direction are put in fresh every turn and never saved into the story. When the stance changes, the old one is gone completely.

A stance is written with "he", not the character's name, and describes his manner, not props. "He gives nothing away" works better than "he grips his axe", because a named prop turns up in every reply.

## What it is made with

- Rust and GPUI, quick to open and quick to type in.
- The model runs inside the app. Muse is the first one.
- It starts empty. The goblin is its first character.

## Still for Jake to rule

- Whether the vibe and the stance are two things, or one thing with a ready-made list to pick from.
