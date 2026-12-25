use llama_cpp_2::{token::LlamaToken, vocab::LlamaVocab};

use crate::turn::{Speaker, Turn};

const BEFORE_THE_SYSTEM_PROMPT: &str =
    "You are an open source large language model trained by Meta Superintelligence Labs

Knowledge cutoff: 2026-02-28.";

const AFTER_THE_CHARACTER: &str = r##"Reasoning strength: 8.

Use the appropriate recipient for each message:

- "self": private reasoning and tool planning.
- "commentary": user-visible intermediate updates while the assistant will continue working, including messages sent to the user before or between tool calls.
- "user": messages that end the assistant turn, such as a completed response or clarification question that waits for the user's reply; do not use for pre-tool updates or partial responses.

# Valid recipients: "self", "commentary", "user"."##;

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
