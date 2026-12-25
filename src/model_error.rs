use std::{fmt, path::PathBuf};

use llama_cpp_2::{
    DecodeError, LlamaCppError, StateSeqError, context::kv_cache::KvCacheConversionError,
    llama_batch::BatchAddError,
};
use tracing::subscriber::SetGlobalDefaultError;

pub enum ModelError {
    LogDidNotStart(SetGlobalDefaultError),
    LlamaDidNotStart(LlamaCppError),
    NotAModel(PathBuf),
    DidNotLoad {
        path: PathBuf,
        llama_said: String,
    },
    NoMemoryForAStory {
        path: PathBuf,
        tokens: usize,
        llama_said: String,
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
                write!(
                    f,
                    "{} did not load. llama.cpp said: {llama_said}",
                    path.display()
                )
            }
            ModelError::NoMemoryForAStory {
                path,
                tokens,
                llama_said,
            } => write!(
                f,
                "{} loaded, but there was no memory left for a story of {tokens} tokens. llama.cpp said: {llama_said}",
                path.display()
            ),
        }
    }
}

pub enum TurnError {
    StoryTooLong {
        story: usize,
        held: usize,
        kept_for_the_reply: usize,
    },
    TokenDidNotFit {
        position: usize,
        error: BatchAddError,
    },
    ReadingStopped {
        position: usize,
        error: DecodeError,
        llama_said: String,
    },
    SaidNothing,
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
                "The story is {story} tokens long. The model holds {held}, and {kept_for_the_reply} of those are kept for the reply."
            ),
            TurnError::TokenDidNotFit { position, error } => {
                write!(f, "Token {position} of the story did not fit: {error}")
            }
            TurnError::ReadingStopped {
                position,
                error,
                llama_said,
            } => write!(
                f,
                "The model stopped reading at token {position}: {error}. llama.cpp said: {llama_said}"
            ),
            TurnError::SaidNothing => {
                write!(
                    f,
                    "The model finished its turn without saying anything. Send again to let it try once more."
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
