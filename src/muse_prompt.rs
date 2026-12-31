use llama_cpp_2::{token::LlamaToken, vocab::LlamaVocab};

use crate::{
    card::{Card, CardNotUnderstood, CardWords, Introduction, WrittenCards},
    card_system,
    turn::{Memory, Message, Roll, Telling, Turn},
};

const SYSTEM_PROMPT: &str = include_str!("story_prompt.txt");

const BEFORE_THE_SYSTEM_PROMPT: &str =
    "You are an open source large language model trained by Meta Superintelligence Labs

Knowledge cutoff: 2026-02-28.";

const AFTER_THE_CHARACTER: &str = r##"Reasoning strength: 8.

Use the appropriate recipient for each message:

- "self": private reasoning and tool planning.
- "commentary": user-visible intermediate updates while the assistant will continue working, including messages sent to the user before or between tool calls.
- "user": messages that end the assistant turn, such as a completed response or clarification question that waits for the user's reply; do not use for pre-tool updates or partial responses.

# Valid recipients: "self", "commentary", "user"."##;

const WHEN_THE_CHARACTER_DECIDES: &str = "In this reply, only other people speak, and the story moves one small step. Nobody gives the user's person what they want just because they asked for it. Unless a stage direction above settles it, they decide as that person really would, feeling the way they feel now: somebody wary asks who this is and what they are after, or says no, long before they say yes, and somebody glad of them is glad. Every line in quotation marks belongs to somebody other than the user's person. Stop where the user would answer.";

const WHEN_THE_DICE_DECIDE: &str = "In this reply, only other people speak. If the user's person tried something that could go either way, show it turning out the way it is settled above, now, in this reply. If they only asked for something, nobody gives it to them just because they asked: they decide as that person really would, feeling the way they feel now. Every line in quotation marks belongs to somebody other than the user's person. Stop where the user would answer.";

pub struct Heading(pub String);

enum Role {
    System,
    User,
    CharacterToUser,
}

pub enum Mark {
    Start,
    Message,
    EndOfMessage,
}

pub enum Part {
    Heading(Heading),
    Thinking,
    Speaking,
}

pub fn write_story(vocab: &LlamaVocab, telling: &Telling) -> Vec<LlamaToken> {
    let mut prompt = vec![vocab.bos()];

    let system = format!(
        "{BEFORE_THE_SYSTEM_PROMPT}\n\n{}\n\n{}\n\n{AFTER_THE_CHARACTER}",
        SYSTEM_PROMPT.trim(),
        telling.character.0.trim()
    );
    write_message(vocab, &mut prompt, Role::System, &system);

    for message in &telling.messages {
        match message {
            Message::You { words, .. } => write_message(vocab, &mut prompt, Role::User, &words.0),
            Message::Character { words } => {
                write_message(vocab, &mut prompt, Role::CharacterToUser, &words.0)
            }
        }
    }

    prompt
}

pub fn write_after_the_story(vocab: &LlamaVocab, turn: &Turn) -> Vec<LlamaToken> {
    let mut prompt = Vec::new();

    if !turn.world.elsewhere.is_empty() {
        let mut world =
            "Others in this world. Bring one in when the story calls for them:".to_owned();
        for card in &turn.world.elsewhere {
            let names = card_system::names_in_a_line(&card.names);
            let introduction = card.introduction.0.trim();
            if names.is_empty() {
                world.push_str(&format!("\n- {introduction}"));
            } else {
                world.push_str(&format!("\n- {names}: {introduction}"));
            }
        }
        write_message(vocab, &mut prompt, Role::System, &world);
    }
    if !turn.world.in_the_scene.is_empty() {
        let mut scene =
            "In this scene. All of this is true, and what anybody here remembers really happened, in this story or before it. Let it show in how they treat the user's person. Play it, and do not recite it:".to_owned();
        for card in &turn.world.in_the_scene {
            scene.push_str(&whole_card(card));
        }
        write_message(vocab, &mut prompt, Role::System, &scene);
    }
    if let Some(vibe) = &turn.vibe {
        write_message(vocab, &mut prompt, Role::System, &vibe.0);
    }
    if let Some(direction) = &turn.direction {
        write_message(vocab, &mut prompt, Role::System, &direction.0);
    }
    let rolled = match turn.telling.messages.last() {
        Some(Message::You { roll, .. }) => *roll,
        Some(Message::Character { .. }) | None => None,
    };
    let last_word = if let Some(roll) = rolled {
        let outcome = match roll {
            Roll::One => {
                "goes badly wrong: they do not get what they were after, and they are worse off than before"
            }
            Roll::Two => "fails: they do not get what they were after",
            Roll::Three => "half works: they get part of what they were after, and not the rest",
            Roll::Four => {
                "works, at a price: they do get what they were after, and it costs them something"
            }
            Roll::Five => "works: they get what they were after",
            Roll::Six => {
                "works far better than they had any right to expect: they get what they were after, and more"
            }
        };
        let luck = format!(
            "If the user's person tries something this turn that could go either way, it {outcome}. That is settled. Show it happening this turn. If they are only talking, or doing something anybody could do, play it as it would really go. Never mention luck."
        );
        write_message(vocab, &mut prompt, Role::System, &luck);
        WHEN_THE_DICE_DECIDE
    } else {
        WHEN_THE_CHARACTER_DECIDES
    };
    write_message(vocab, &mut prompt, Role::System, last_word);
    prompt.extend(vocab.tokenize(b"<|start|>assistant", false, true));

    prompt
}

pub fn write_memory_after_the_story(vocab: &LlamaVocab, memory: &Memory) -> Vec<LlamaToken> {
    let mut request = r##"The story stops here for a moment. Write down who and what is in this world, so that it can be remembered in another story.

Go through everybody who was in the story, one at a time. Write a card for each of them who now knows, thinks or remembers something new, and a new card for every new person or place that matters. If somebody keeps a count, write down what it stands at. Do not write a card for the user's person. Leave out any card that has not changed.

Write each card like this:

## Their name, and anything else they are called, with commas between
Who they are, in one short sentence, on a line of its own.
What they are like. Then what they now know and remember about the user's person, as plain facts. Always call them "the user's person", and if they gave a name, say once what it is, like this: the user's person (Sam).

Keep everything a card already says, unless the story changed it. A card is at most 120 words. Write the cards and nothing else."##
        .to_owned();
    let mut named = memory.cards.iter().filter(|card| !card.names.is_empty());
    if let Some(first) = named.next() {
        request.push_str("\n\nThe cards so far:");
        request.push_str(&whole_card(first));
        for card in named {
            request.push_str(&whole_card(card));
        }
    }

    let mut prompt = Vec::new();
    write_message(vocab, &mut prompt, Role::System, &request);
    prompt.extend(vocab.tokenize(b"<|start|>assistant", false, true));
    prompt
}

pub fn read_cards(written: &str) -> WrittenCards {
    let mut read = WrittenCards {
        cards: Vec::new(),
        not_understood: Vec::new(),
    };
    for card in format!("\n{written}").split("\n## ").skip(1) {
        let card = card.trim();
        let (names, about) = card.split_once('\n').unwrap_or((card, ""));
        let about = about.trim();
        let (introduction, words) = about.split_once('\n').unwrap_or((about, ""));
        let names = card_system::names_from_a_line(names);
        if names.is_empty() || introduction.is_empty() {
            let first_line = card.lines().next().unwrap_or_default();
            read.not_understood
                .push(CardNotUnderstood(first_line.to_owned()));
        } else {
            read.cards.push(Card {
                names,
                introduction: Introduction(introduction.trim().to_owned()),
                words: CardWords(words.trim().to_owned()),
                earlier: Vec::new(),
            });
        }
    }
    read
}

fn whole_card(card: &Card) -> String {
    format!(
        "\n\n## {}\n{}\n{}",
        card_system::names_in_a_line(&card.names),
        card.introduction.0.trim(),
        card.words.0.trim()
    )
}

pub fn mark(words: &str) -> Option<Mark> {
    match words {
        "<|start|>" => Some(Mark::Start),
        "<|message|>" => Some(Mark::Message),
        "<|eom|>" => Some(Mark::EndOfMessage),
        _ => None,
    }
}

pub fn part_under(heading: &Heading) -> Part {
    if heading.0.contains("to=user") {
        Part::Speaking
    } else {
        Part::Thinking
    }
}

fn write_message(vocab: &LlamaVocab, prompt: &mut Vec<LlamaToken>, role: Role, words: &str) {
    let role = match role {
        Role::System => "system",
        Role::User => "user",
        Role::CharacterToUser => "assistant to=user",
    };
    prompt.extend(vocab.tokenize(b"<|start|>", false, true));
    prompt.extend(vocab.tokenize(role.as_bytes(), false, false));
    prompt.extend(vocab.tokenize(b"<|message|>", false, true));
    prompt.extend(vocab.tokenize(words.as_bytes(), false, false));
    prompt.extend(vocab.tokenize(b"<|eot|>", false, true));
}
