use std::{fmt, path::PathBuf};

use tracing::subscriber::SetGlobalDefaultError;

use crate::{
    card::CardNotUnderstood,
    files::FileError,
    model_error::{ModelError, RememberingError, TurnError},
    story_file::UnsavedStory,
    trouble_log::LOG,
};

pub enum Trouble {
    Model(ModelError),
    Turn(TurnError),
    Remembering(RememberingError),
    CardNotUnderstood(CardNotUnderstood),
    StillRemembering,
    NothingSaidYet,
    LlamaLogNotStarted(SetGlobalDefaultError),
    ModelThreadEnded,
    FilePickerNotOpened(FilePickerError),
    ModelNotRemembered(FileError),
    RememberedModelNotRead(RememberedModelError),
    ShelfNotOpened(FileError),
    StoryNotOpened(StoryNotOpened),
    StoriesNotSaved(Vec<UnsavedStory>),
    SavingThreadEnded,
    ClosingLosesWriting(NotSaved),
    SavedAfterAll,
    ClosedWithoutSaving(Vec<UnsavedStory>),
    ClosingStopsRemembering,
    PicturesNotOpened(FileError),
    PictureNotAdded(PictureNotAdded),
    NotLocked(FileError),
    WindowNotOpened(WindowSaid),
    LogNotWritten(FileError),
}

pub enum NotSaved {
    Stories(Vec<UnsavedStory>),
    TookTooLong,
    SavingThreadEnded,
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
    NotAKindStageShows(PathBuf),
    NotReadAsAPicture { path: PathBuf, said: PictureSaid },
    NoPictureShelf,
    NotCopied(FileError),
}

pub struct PictureSaid(pub String);

pub fn is_still_true(trouble: &Trouble) -> bool {
    match trouble {
        Trouble::Model(_)
        | Trouble::ModelThreadEnded
        | Trouble::RememberedModelNotRead(_)
        | Trouble::LlamaLogNotStarted(_)
        | Trouble::ShelfNotOpened(_)
        | Trouble::PicturesNotOpened(_)
        | Trouble::StoriesNotSaved(_)
        | Trouble::SavingThreadEnded
        | Trouble::NotLocked(_)
        | Trouble::LogNotWritten(_) => true,
        Trouble::Turn(_)
        | Trouble::Remembering(_)
        | Trouble::CardNotUnderstood(_)
        | Trouble::StillRemembering
        | Trouble::NothingSaidYet
        | Trouble::FilePickerNotOpened(_)
        | Trouble::ModelNotRemembered(_)
        | Trouble::StoryNotOpened(_)
        | Trouble::ClosingLosesWriting(_)
        | Trouble::SavedAfterAll
        | Trouble::ClosedWithoutSaving(_)
        | Trouble::ClosingStopsRemembering
        | Trouble::PictureNotAdded(_)
        | Trouble::WindowNotOpened(_) => false,
    }
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Trouble::Model(error) => write!(f, "{error}"),
            Trouble::Turn(error) => write!(f, "{error}"),
            Trouble::Remembering(error) => write!(f, "{error}"),
            Trouble::CardNotUnderstood(CardNotUnderstood(first_line)) => write!(
                f,
                "The model wrote a card Stage could not read, so it was left out. It began: {first_line}"
            ),
            Trouble::StillRemembering => f.write_str(
                "The model is still writing down what everybody knows. Wait until it has finished, or press Stop.",
            ),
            Trouble::NothingSaidYet => {
                f.write_str("Say or do something first, and the direction goes with it.")
            }
            Trouble::LlamaLogNotStarted(error) => write!(
                f,
                "The model still works, but if it fails, Stage will not be able to say why: {error}"
            ),
            Trouble::ModelThreadEnded => write!(
                f,
                "The part of Stage that runs the model has stopped. Close Stage and open it again. The reason is in {LOG}."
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
            Trouble::StoriesNotSaved(unsaved) => {
                f.write_str("Stage keeps trying to save.")?;
                write_unsaved(f, unsaved)
            }
            Trouble::SavingThreadEnded => write!(
                f,
                "Stage has stopped saving. To keep what was said, press Story, then Copy this story, and put it somewhere else. Anything in a box or on a card can be copied from there. Then close Stage and open it again. The reason is in {LOG}."
            ),
            Trouble::ClosingLosesWriting(not_saved) => {
                f.write_str(
                    "Closing Stage now would lose what was written last. To keep what was said, press Story, then Copy this story. Anything in a box or on a card can be copied from there. To close anyway, close Stage again.",
                )?;
                match not_saved {
                    NotSaved::Stories(unsaved) => write_unsaved(f, unsaved),
                    NotSaved::TookTooLong => f.write_str(" Saving is taking a very long time."),
                    NotSaved::SavingThreadEnded => {
                        write!(f, " Stage has stopped saving, and the reason is in {LOG}.")
                    }
                }
            }
            Trouble::SavedAfterAll => {
                f.write_str("Everything is saved now, so Stage can be closed.")
            }
            Trouble::ClosedWithoutSaving(unsaved) => {
                f.write_str("Stage closed without saving.")?;
                write_unsaved(f, unsaved)
            }
            Trouble::ClosingStopsRemembering => f.write_str(
                "The model is still writing down what everybody knows. Wait until it has finished, or close Stage again to close without it.",
            ),
            Trouble::PicturesNotOpened(error) => write!(f, "The pictures did not open. {error}"),
            Trouble::PictureNotAdded(PictureNotAdded::NotAKindStageShows(path)) => write!(
                f,
                "{} is not a kind of picture Stage can show. It can show jpg, png, webp, gif and bmp.",
                path.display()
            ),
            Trouble::PictureNotAdded(PictureNotAdded::NotReadAsAPicture { path, said }) => {
                write!(f, "{} could not be read as a picture: {}", path.display(), said.0)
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
            Trouble::LogNotWritten(error) => {
                write!(f, "What goes wrong is not being written down in {LOG}. {error}")
            }
        }
    }
}

fn write_unsaved(f: &mut fmt::Formatter<'_>, unsaved: &[UnsavedStory]) -> fmt::Result {
    for story in unsaved {
        write!(
            f,
            " Not saved: the story that begins \"{}\". {}.",
            story.beginning.0, story.error
        )?;
    }
    Ok(())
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
