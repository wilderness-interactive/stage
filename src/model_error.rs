use std::{fmt, io, path::PathBuf};

use llama_cpp_2::{
    DecodeError, LlamaContextLoadError, LlamaCppError, LlamaModelLoadError, StateSeqError,
    context::kv_cache::KvCacheConversionError, llama_batch::BatchAddError,
};

use crate::{
    llama_log::LlamaSaid,
    tokens::{Place, Tokens},
};

pub enum ModelError {
    LlamaDidNotStart(LlamaCppError),
    FileNotOpened {
        path: PathBuf,
        error: io::Error,
    },
    NotAModel {
        path: PathBuf,
        llama_said: LlamaSaid,
    },
    DidNotLoad {
        path: PathBuf,
        error: LlamaModelLoadError,
        llama_said: LlamaSaid,
    },
    NoRoomMadeForAStory {
        path: PathBuf,
        tokens: Tokens,
        error: LlamaContextLoadError,
        llama_said: LlamaSaid,
    },
}

pub enum TurnError {
    NoModelLoaded,
    StoryIsFull { story: Tokens, held: Tokens },
    RanOutOfRoom { held: Tokens },
    SaidNothing,
    Stumbled(Stumble),
}

pub enum RememberingError {
    NoModelLoaded,
    TooMuchToRead {
        story: Tokens,
        cards: Tokens,
        held: Tokens,
    },
    RanOutOfRoom {
        held: Tokens,
    },
    WroteNoCards,
    Stumbled(Stumble),
}

pub enum Stumble {
    TokenDidNotFit {
        place: Place,
        error: BatchAddError,
    },
    ReadingStopped {
        place: Place,
        error: DecodeError,
        llama_said: LlamaSaid,
    },
    WordsDidNotFit {
        place: Place,
    },
    EndOfStoryNotKept(StateSeqError),
    EndOfStoryNotReturnedTo(StateSeqError),
    WhatCameAfterNotTakenOut(KvCacheConversionError),
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelError::LlamaDidNotStart(error) => write!(f, "llama.cpp did not start: {error}"),
            ModelError::FileNotOpened { path, error } => {
                write!(f, "{} did not open: {error}", path.display())
            }
            ModelError::NotAModel { path, llama_said } => write!(
                f,
                "{} is not a model Stage can read. It needs a .gguf file, whole. {llama_said}",
                path.display()
            ),
            ModelError::DidNotLoad {
                path,
                error,
                llama_said,
            } => write!(f, "{} did not load: {error}. {llama_said}", path.display()),
            ModelError::NoRoomMadeForAStory {
                path,
                tokens,
                error,
                llama_said,
            } => write!(
                f,
                "{} loaded, but it could not make room for a story of {tokens}: {error}. {llama_said}. If the graphics card is full, close something that is using it.",
                path.display()
            ),
        }
    }
}

impl fmt::Display for TurnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TurnError::NoModelLoaded => {
                f.write_str("No model is loaded, so nobody can answer. Choose a model.")
            }
            TurnError::StoryIsFull { story, held } => write!(
                f,
                "With what you just wrote, this story is {story} long, and the model holds {held} with everything else that has to go in. Your words are back in their box. If they are very long, make them shorter. If the story is, press World, then Remember this story, and when that has finished, start a new one. Everybody will still know you."
            ),
            TurnError::RanOutOfRoom { held } => write!(
                f,
                "The model ran out of room in the middle of a sentence, at {held}. What it said is kept."
            ),
            TurnError::SaidNothing => f.write_str(
                "The model finished its turn without saying anything. Send again to let it try once more.",
            ),
            TurnError::Stumbled(stumble) => write!(f, "{stumble} If it had not said anything yet, send again. If it had, that is kept, and you can say something to go on."),
        }
    }
}

impl fmt::Display for RememberingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RememberingError::NoModelLoaded => {
                f.write_str("No model is loaded, so nobody can remember this story. Choose a model.")
            }
            RememberingError::TooMuchToRead { story, cards, held } => write!(
                f,
                "The story was not remembered. It is {story} long and its cards are {cards}, and the model holds {held}. Make some of the cards shorter, and press Remember this story again."
            ),
            RememberingError::RanOutOfRoom { held } => write!(
                f,
                "The story was not remembered. The model ran out of room at {held}, before it had written every card. Press Remember this story to let it try once more."
            ),
            RememberingError::WroteNoCards => f.write_str(
                "The model wrote no cards. Either nobody has learned anything new, or it is worth pressing Remember this story once more.",
            ),
            RememberingError::Stumbled(stumble) => write!(
                f,
                "The story was not remembered. {stumble} Press Remember this story to let it try once more."
            ),
        }
    }
}

impl fmt::Display for Stumble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Stumble::TokenDidNotFit { place, error } => {
                write!(f, "The story did not fit at {place}: {error}.")
            }
            Stumble::ReadingStopped {
                place,
                error,
                llama_said,
            } => write!(
                f,
                "The model stopped reading at {place}: {error}. {llama_said}."
            ),
            Stumble::WordsDidNotFit { place } => {
                write!(f, "The model's words at {place} could not be read as text.")
            }
            Stumble::EndOfStoryNotKept(error) => write!(
                f,
                "The model's place at the end of the story was not kept: {error}."
            ),
            Stumble::EndOfStoryNotReturnedTo(error) => write!(
                f,
                "The model did not return to the end of the story: {error}."
            ),
            Stumble::WhatCameAfterNotTakenOut(error) => write!(
                f,
                "What came after the story was not taken out, so the model will read the story again from the start: {error}."
            ),
        }
    }
}
