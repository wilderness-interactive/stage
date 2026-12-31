use std::{fmt, io, path::PathBuf};

use crate::model_error::{ModelError, TurnError};

pub enum Trouble {
    Model(ModelError),
    Turn(TurnError),
    ModelThreadEnded,
    FilePickerNotOpened(FilePickerSaid),
    ModelNotRemembered(io::Error),
    RememberedModelNotRead(io::Error),
    ShelfNotOpened(io::Error),
    PicturesNotOpened(io::Error),
    StoryNotOpened(StoryNotOpened),
    StoryNotSaved(io::Error),
    PictureNotAdded {
        path: PathBuf,
        error: io::Error,
    },
    SavingThreadEnded,
    WindowNotOpened(WindowSaid),
    NotLogged {
        trouble: Box<Trouble>,
        error: io::Error,
    },
}

pub struct FilePickerSaid(pub String);

pub struct WindowSaid(pub String);

pub enum StoryNotOpened {
    NotRead {
        path: PathBuf,
        error: io::Error,
    },
    SetAside {
        error: serde_json::Error,
        kept: PathBuf,
    },
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Trouble::Model(error) => write!(f, "{error}"),
            Trouble::Turn(error) => write!(f, "{error}"),
            Trouble::ModelThreadEnded => f.write_str(
                "The part of Stage that runs the model has stopped. Your story is saved. Close Stage and open it again. The reason is in stage.log.",
            ),
            Trouble::FilePickerNotOpened(said) => {
                write!(f, "The file picker did not open: {}", said.0)
            }
            Trouble::ModelNotRemembered(error) => write!(
                f,
                "The model will load, but Stage could not write down where it is: {error}"
            ),
            Trouble::RememberedModelNotRead(error) => write!(
                f,
                "Stage could not read which model you used last: {error}. Choose it again."
            ),
            Trouble::ShelfNotOpened(error) => {
                write!(f, "The saved stories could not be found: {error}")
            }
            Trouble::PicturesNotOpened(error) => {
                write!(f, "The pictures could not be found: {error}")
            }
            Trouble::StoryNotOpened(story) => write!(f, "{story}"),
            Trouble::PictureNotAdded { path, error } => {
                write!(f, "{} could not be added: {error}", path.display())
            }
            Trouble::StoryNotSaved(error) => write!(f, "The story was not saved: {error}"),
            Trouble::SavingThreadEnded => f.write_str(
                "Stage has stopped saving. Copy anything you want to keep, then close Stage and open it again. The reason is in stage.log.",
            ),
            Trouble::WindowNotOpened(said) => write!(f, "The window did not open: {}", said.0),
            Trouble::NotLogged { trouble, error } => {
                write!(f, "{trouble}\nThis could not be written to stage.log: {error}")
            }
        }
    }
}

impl fmt::Display for StoryNotOpened {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoryNotOpened::NotRead { path, error } => {
                write!(f, "{} could not be read: {error}.", path.display())
            }
            StoryNotOpened::SetAside { error, kept } => write!(
                f,
                "A story did not open: {error}. It is kept at {}.",
                kept.display()
            ),
        }
    }
}
