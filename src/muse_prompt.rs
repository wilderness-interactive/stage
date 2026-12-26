use llama_cpp_2::{token::LlamaToken, vocab::LlamaVocab};

use crate::turn::{Roll, Speaker, Turn};

const BEFORE_THE_SYSTEM_PROMPT: &str =
    "You are an open source large language model trained by Meta Superintelligence Labs

Knowledge cutoff: 2026-02-28.";

const AFTER_THE_CHARACTER: &str = r##"Reasoning strength: 8.

Use the appropriate recipient for each message:

- "self": private reasoning and tool planning.
- "commentary": user-visible intermediate updates while the assistant will continue working, including messages sent to the user before or between tool calls.
- "user": messages that end the assistant turn, such as a completed response or clarification question that waits for the user's reply; do not use for pre-tool updates or partial responses.

# Valid recipients: "self", "commentary", "user"."##;

const THE_USER_SPEAKS_FOR_THEMSELVES: &str = "Show what comes of what the user's person did this turn, through to how it turns out. Never write a line of speech for the user's person: where they must have said something, tell it in a few words and go on. Then stop, at the point where the user would answer.";

pub enum Part {
    Heading(String),
    Thinking,
    Speaking,
}

pub fn write_story(vocab: &LlamaVocab, turn: &Turn) -> Vec<LlamaToken> {
    let mut prompt = vec![vocab.bos()];

    let system = format!(
        "{BEFORE_THE_SYSTEM_PROMPT}\n\n{}\n\n{}\n\n{AFTER_THE_CHARACTER}",
        turn.system_prompt, turn.character
    );
    write_message(vocab, &mut prompt, "system", &system);

    for message in &turn.story {
        match message.speaker {
            Speaker::You => write_message(vocab, &mut prompt, "user", &message.words),
            Speaker::Character => {
                write_message(vocab, &mut prompt, "assistant to=user", &message.words)
            }
        }
    }

    prompt
}

pub fn write_vibe_direction_and_opening(vocab: &LlamaVocab, turn: &Turn) -> Vec<LlamaToken> {
    let mut prompt = Vec::new();

    if let Some(vibe) = &turn.vibe {
        write_message(vocab, &mut prompt, "system", vibe);
    }
    if let Some(direction) = &turn.direction {
        write_message(vocab, &mut prompt, "system", direction);
    }
    if let Some(roll) = turn.roll {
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
        write_message(vocab, &mut prompt, "system", &luck);
    }
    write_message(vocab, &mut prompt, "system", THE_USER_SPEAKS_FOR_THEMSELVES);
    prompt.extend(vocab.tokenize(b"<|start|>assistant", false, true));

    prompt
}

pub fn part_under(heading: &str) -> Part {
    if heading.contains("to=user") {
        Part::Speaking
    } else {
        Part::Thinking
    }
}

fn write_message(vocab: &LlamaVocab, prompt: &mut Vec<LlamaToken>, role: &str, words: &str) {
    prompt.extend(vocab.tokenize(b"<|start|>", false, true));
    prompt.extend(vocab.tokenize(role.as_bytes(), false, false));
    prompt.extend(vocab.tokenize(b"<|message|>", false, true));
    prompt.extend(vocab.tokenize(words.as_bytes(), false, false));
    prompt.extend(vocab.tokenize(b"<|eot|>", false, true));
}
