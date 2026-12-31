use std::{
    cmp::Reverse,
    fs,
    hash::{BuildHasher, Hasher, RandomState},
    path::Path,
    thread,
    time::{Duration, SystemTime},
};

use async_channel::{Receiver, Sender};
use serde::{Deserialize, Serialize};

use crate::{
    card::Card,
    files::{self, FileError, StageFolder},
    picture_system::PictureFileName,
    stage::{Luck, Padlock},
    trouble::{StoryNotOpened, Trouble},
    trouble_log,
    turn::{Character, DirectionWords, Message, Vibe, YourWords},
};

const BEFORE_TRYING_AGAIN: Duration = Duration::from_secs(1);

pub struct ShelvedStory {
    pub file_name: StoryFileName,
    pub story: Story,
}

#[derive(Clone, PartialEq)]
pub struct StoryFileName(pub String);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Story {
    pub character: Character,
    pub vibe: Vibe,
    #[serde(rename = "story")]
    pub messages: Vec<Message>,
    pub you: YourWords,
    pub direction: DirectionWords,
    pub padlock: Padlock,
    #[serde(default)]
    pub luck: Luck,
    #[serde(default)]
    pub cards: Vec<Card>,
    #[serde(default)]
    pub picture: Option<PictureFileName>,
}

pub struct SavingOrder {
    pub story: ShelvedStory,
    pub answer: Option<Sender<Result<(), FileError>>>,
}

pub enum SavingNews {
    Saved,
    NotSaved(FileError),
}

pub fn run(orders: Receiver<SavingOrder>, news: Sender<SavingNews>) {
    while let Ok(order) = orders.recv_blocking() {
        let mut waiting = vec![order.story];
        let mut answer = order.answer;
        let mut tried_before = false;
        let mut told = false;
        loop {
            while let Ok(newer) = orders.try_recv() {
                waiting.retain(|story| story.file_name != newer.story.file_name);
                waiting.push(newer.story);
                answer = newer.answer.or(answer);
            }

            let mut failed = None;
            waiting.retain(|story| match save(story) {
                Ok(()) => false,
                Err(error) => {
                    failed = Some(error);
                    true
                }
            });

            let Some(error) = failed else {
                if let Some(answer) = answer {
                    answer.send_blocking(Ok(())).ok(); // the window is closing
                }
                if told && news.send_blocking(SavingNews::Saved).is_err() {
                    return;
                }
                break;
            };
            if orders.is_closed() {
                trouble_log::write(&Trouble::StoryNotSaved(error)).ok(); // nobody is left to tell
                return;
            }
            if let Some(answer) = answer.take() {
                answer.send_blocking(Err(error)).ok(); // the window is closing
                told = true;
            } else if tried_before && !told {
                if news.send_blocking(SavingNews::NotSaved(error)).is_err() {
                    return;
                }
                told = true;
            }
            tried_before = true;
            thread::sleep(BEFORE_TRYING_AGAIN);
        }
    }
}

pub fn new_file_name() -> StoryFileName {
    StoryFileName(format!(
        "{:016x}.json",
        RandomState::new().build_hasher().finish()
    ))
}

pub fn open_all() -> Result<(Vec<ShelvedStory>, Vec<StoryNotOpened>), FileError> {
    let mut stories = Vec::new();
    let mut not_opened = Vec::new();
    for path in files::files_in(&files::folder_in_stage(StageFolder::Stories)?)? {
        let (Some(kind), Some(name)) = (path.extension(), path.file_name()) else {
            continue;
        };
        if kind != "json" {
            continue;
        }
        let file_name = StoryFileName(name.to_string_lossy().into_owned());
        match open(&path) {
            Ok(story) => stories.push((last_saved(&path), ShelvedStory { file_name, story })),
            Err(error) => not_opened.push(error),
        }
    }

    stories.sort_by_key(|(saved, _)| Reverse(*saved));
    let shelf = stories.into_iter().map(|(_, story)| story).collect();
    Ok((shelf, not_opened))
}

fn last_saved(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|about| about.modified()).ok() // a story with no time goes last
}

fn open(path: &Path) -> Result<Story, StoryNotOpened> {
    let file = files::read(path).map_err(StoryNotOpened::NotRead)?;
    match serde_json::from_slice(&file) {
        Ok(story) => Ok(story),
        Err(error) => {
            let kept = path.with_extension(format!(
                "{:016x}.unopened",
                RandomState::new().build_hasher().finish()
            ));
            match files::rename(path, &kept) {
                Ok(()) => Err(StoryNotOpened::SetAside { error, kept }),
                Err(because) => Err(StoryNotOpened::NotSetAside {
                    path: path.to_owned(),
                    error,
                    because,
                }),
            }
        }
    }
}

fn save(shelved: &ShelvedStory) -> Result<(), FileError> {
    let path = files::folder_in_stage(StageFolder::Stories)?.join(&shelved.file_name.0);
    let story = serde_json::to_vec_pretty(&shelved.story).map_err(|error| FileError::Failed {
        act: files::FileAct::Write,
        path: path.clone(),
        error: error.into(),
    })?;
    files::write_whole_then_replace(&path, &story)
}
