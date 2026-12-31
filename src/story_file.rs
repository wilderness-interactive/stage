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
    files::{self, FileError},
    picture_system::PictureFileName,
    stage::{Luck, Padlock},
    trouble::StoryNotOpened,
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

pub enum SavingNews {
    Saved,
    NotSaved(FileError),
}

pub fn run(stories: Receiver<ShelvedStory>, news: Sender<SavingNews>) {
    while let Ok(story) = stories.recv_blocking() {
        let mut waiting = vec![story];
        let mut failed_before = false;
        loop {
            while let Ok(newer) = stories.try_recv() {
                waiting.retain(|story| story.file_name != newer.file_name);
                waiting.push(newer);
            }

            let mut failed = None;
            waiting.retain(|story| match save(story) {
                Ok(()) => false,
                Err(error) => {
                    failed = Some(error);
                    true
                }
            });

            match failed {
                None => {
                    if failed_before && news.send_blocking(SavingNews::Saved).is_err() {
                        return;
                    }
                    break;
                }
                Some(error) => {
                    if !failed_before && news.send_blocking(SavingNews::NotSaved(error)).is_err() {
                        return;
                    }
                    if stories.is_closed() {
                        return;
                    }
                    failed_before = true;
                    thread::sleep(BEFORE_TRYING_AGAIN);
                }
            }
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
    for path in files::files_in(&files::folder_in_stage("stories")?)? {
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
            let kept = path.with_extension("json.unopened");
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
    let path = files::folder_in_stage("stories")?.join(&shelved.file_name.0);
    let story = serde_json::to_vec_pretty(&shelved.story).map_err(|error| FileError::Failed {
        act: files::FileAct::Write,
        path: path.clone(),
        error: error.into(),
    })?;
    files::write_whole_then_replace(&path, &story)
}
