use std::{fmt, path::PathBuf};

use tracing::subscriber::SetGlobalDefaultError;

use crate::{
    files::FileError,
    model_error::{ModelError, TurnError},
};

pub enum Trouble {
    Model(ModelError),
    Turn(TurnError),
    LlamaLogNotStarted(SetGlobalDefaultError),
    ModelThreadEnded,
    FilePickerNotOpened(FilePickerError),
    ModelNotRemembered(FileError),
    RememberedModelNotRead(RememberedModelError),
    ShelfNotOpened(FileError),
    StoryNotOpened(StoryNotOpened),
    StoryNotSaved(FileError),
    SavingThreadEnded,
    PicturesNotOpened(FileError),
    PictureNotAdded(PictureNotAdded),
    NotLocked(FileError),
    WindowNotOpened(WindowSaid),
    NotLogged {
        trouble: Box<Trouble>,
        error: FileError,
    },
}

pub struct WindowSaid(pub String);

pub enum FilePickerError {
    NotOpened(WindowSaid),
    ClosedWithoutAnAnswer,
}

pub enum RememberedModelError {
    NotRead(FileError),
    NotUnderstood(serde_json::Error),
}

pub enum StoryNotOpened {
    NotRead(FileError),
    SetAside {
        error: serde_json::Error,
        kept: PathBuf,
    },
    NotSetAside {
        path: PathBuf,
        error: serde_json::Error,
        because: FileError,
    },
}

pub enum PictureNotAdded {
    NotAPicture(PathBuf),
    NoPictureShelf,
    NotCopied(FileError),
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Trouble::Model(error) => write!(f, "{error}"),
            Trouble::Turn(error) => write!(f, "{error}"),
            Trouble::LlamaLogNotStarted(error) => write!(
                f,
                "The model still works, but if it fails, Stage will not be able to say why: {error}"
            ),
            Trouble::ModelThreadEnded => f.write_str(
                "The part of Stage that runs the model has stopped. Your story is saved. Close Stage and open it again. The reason is in stage.log.",
            ),
            Trouble::FilePickerNotOpened(FilePickerError::NotOpened(said)) => {
                write!(f, "The file picker did not open: {}", said.0)
            }
            Trouble::FilePickerNotOpened(FilePickerError::ClosedWithoutAnAnswer) => {
                f.write_str("The file picker closed without giving an answer. Try it again.")
            }
            Trouble::ModelNotRemembered(error) => write!(
                f,
                "The model will load, but you will have to choose it again next time. {error}"
            ),
            Trouble::RememberedModelNotRead(RememberedModelError::NotRead(error)) => {
                write!(f, "Choose your model again. {error}")
            }
            Trouble::RememberedModelNotRead(RememberedModelError::NotUnderstood(error)) => write!(
                f,
                "Choose your model again. What Stage wrote down about the last one makes no sense: {error}"
            ),
            Trouble::ShelfNotOpened(error) => write!(f, "The shelf did not open. {error}"),
            Trouble::StoryNotOpened(error) => write!(f, "{error}"),
            Trouble::StoryNotSaved(error) => {
                write!(f, "The story is not saved yet, and Stage keeps trying. {error}")
            }
            Trouble::SavingThreadEnded => f.write_str(
                "Stage has stopped saving. Copy anything you want to keep, then close Stage and open it again. The reason is in stage.log.",
            ),
            Trouble::PicturesNotOpened(error) => write!(f, "The pictures did not open. {error}"),
            Trouble::PictureNotAdded(PictureNotAdded::NotAPicture(path)) => {
                write!(f, "{} is not a kind of picture Stage can show.", path.display())
            }
            Trouble::PictureNotAdded(PictureNotAdded::NoPictureShelf) => f.write_str(
                "The picture was not added, because the pictures did not open when Stage did.",
            ),
            Trouble::PictureNotAdded(PictureNotAdded::NotCopied(error)) => {
                write!(f, "The picture was not added. {error}")
            }
            Trouble::NotLocked(error) => write!(
                f,
                "Stage works, but do not open it twice at once, because it cannot tell. {error}"
            ),
            Trouble::WindowNotOpened(said) => write!(f, "The window did not open: {}", said.0),
            Trouble::NotLogged { trouble, error } => {
                write!(f, "{trouble}\nThis is not in stage.log. {error}")
            }
        }
    }
}

impl fmt::Display for StoryNotOpened {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoryNotOpened::NotRead(error) => write!(f, "A story did not open. {error}"),
            StoryNotOpened::SetAside { error, kept } => write!(
                f,
                "A story did not open: {error}. It is kept at {}.",
                kept.display()
            ),
            StoryNotOpened::NotSetAside {
                path,
                error,
                because,
            } => write!(
                f,
                "{} did not open: {error}. Stage left it where it is. {because}",
                path.display()
            ),
        }
    }
}
