use std::{fmt, path::PathBuf};

use llama_cpp_2::{
    DecodeError, LlamaCppError, StateSeqError, context::kv_cache::KvCacheConversionError,
    llama_batch::BatchAddError,
};
use tracing::subscriber::SetGlobalDefaultError;

use crate::{
    llama_log::LlamaSaid,
    tokens::{Place, Tokens},
};

pub enum ModelError {
    LogDidNotStart(SetGlobalDefaultError),
    LlamaDidNotStart(LlamaCppError),
    NotAModel(PathBuf),
    DidNotLoad {
        path: PathBuf,
        llama_said: LlamaSaid,
    },
    NoMemoryForAStory {
        path: PathBuf,
        tokens: Tokens,
        llama_said: LlamaSaid,
    },
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelError::LogDidNotStart(error) => {
                write!(f, "The log for llama.cpp did not start: {error}")
            }
            ModelError::LlamaDidNotStart(error) => write!(f, "llama.cpp did not start: {error}"),
            ModelError::NotAModel(path) => {
                write!(f, "{} could not be read as a GGUF model.", path.display())
            }
            ModelError::DidNotLoad { path, llama_said } => {
                write!(f, "{} did not load. {llama_said}", path.display())
            }
            ModelError::NoMemoryForAStory {
                path,
                tokens,
                llama_said,
            } => write!(
                f,
                "{} loaded, but there was no memory left for a story of {tokens}. {llama_said}",
                path.display()
            ),
        }
    }
}

pub enum TurnError {
    StoryTooLong {
        story: Tokens,
        held: Tokens,
        kept_for_the_reply: Tokens,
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
    SaidNothing,
    WroteNoCards,
    EndOfStoryNotKept(StateSeqError),
    EndOfStoryNotReturnedTo(StateSeqError),
    VibeAndDirectionNotTakenOut(KvCacheConversionError),
}

impl fmt::Display for TurnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TurnError::StoryTooLong {
                story,
                held,
                kept_for_the_reply,
            } => write!(
                f,
                "The story is {story} long. The model holds {held}, and {kept_for_the_reply} of those are kept for the reply."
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
            TurnError::SaidNothing => {
                write!(
                    f,
                    "The model finished its turn without saying anything. Send again to let it try once more."
                )
            }
            TurnError::WroteNoCards => {
                write!(
                    f,
                    "The model did not write any cards. Press Remember this story to let it try once more."
                )
            }
            TurnError::EndOfStoryNotKept(error) => {
                write!(
                    f,
                    "The model's place at the end of the story was not kept: {error}"
                )
            }
            TurnError::EndOfStoryNotReturnedTo(error) => {
                write!(
                    f,
                    "The model did not return to the end of the story: {error}"
                )
            }
            TurnError::VibeAndDirectionNotTakenOut(error) => {
                write!(
                    f,
                    "The vibe and the direction were not taken out after the reply: {error}"
                )
            }
        }
    }
}
