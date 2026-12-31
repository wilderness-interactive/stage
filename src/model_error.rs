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
    NotAModel(PathBuf),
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
    StoryIsFull {
        story: Tokens,
        held: Tokens,
    },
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
    RanOutOfRoom {
        held: Tokens,
    },
    SaidNothing,
    WroteNoCards,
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
            ModelError::NotAModel(path) => write!(
                f,
                "{} is not a model Stage can read. It needs a .gguf file.",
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
                "This story is {story} long, and with what else has to go in, that is all the model's {held} can hold. Press World, then Remember this story, and start a new one. Everybody will still know you."
            ),
            TurnError::TokenDidNotFit { place, error } => {
                write!(f, "The story did not fit at {place}: {error}")
            }
            TurnError::ReadingStopped {
                place,
                error,
                llama_said,
            } => write!(
                f,
                "The model stopped reading at {place}: {error}. {llama_said}"
            ),
            TurnError::WordsDidNotFit { place } => {
                write!(f, "The model's words at {place} could not be read as text.")
            }
            TurnError::RanOutOfRoom { held } => write!(
                f,
                "The model ran out of room in the middle of a sentence, at {held}. What it said is kept."
            ),
            TurnError::SaidNothing => f.write_str(
                "The model finished its turn without saying anything. Send again to let it try once more.",
            ),
            TurnError::WroteNoCards => f.write_str(
                "The model did not write any cards. Press Remember this story to let it try once more.",
            ),
            TurnError::EndOfStoryNotKept(error) => write!(
                f,
                "The model's place at the end of the story was not kept: {error}"
            ),
            TurnError::EndOfStoryNotReturnedTo(error) => {
                write!(f, "The model did not return to the end of the story: {error}")
            }
            TurnError::WhatCameAfterNotTakenOut(error) => write!(
                f,
                "The vibe and the rest were not taken out after the reply, so the model is reading the story again from the start: {error}"
            ),
        }
    }
}
