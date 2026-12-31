use std::{
    env,
    fs::{self, File},
    hash::{BuildHasher, Hasher, RandomState},
    io::{self, Write},
    path::{Path, PathBuf},
};

use async_channel::{Receiver, Sender};
use serde::{Deserialize, Serialize};

use crate::{
    card::Card,
    picture_system::PictureFileName,
    stage::{Luck, Padlock},
    trouble::StoryNotOpened,
    turn::{Character, DirectionWords, Message, Vibe, YourWords},
};

#[derive(Clone, PartialEq)]
pub struct StoryFileName(pub String);

pub struct ShelvedStory {
    pub file_name: StoryFileName,
    pub story: StoryFile,
}

#[derive(Serialize, Deserialize)]
pub struct StoryFile {
    pub character: Character,
    pub vibe: Vibe,
    pub story: Vec<Message>,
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

pub fn run(stories: Receiver<ShelvedStory>, troubles: Sender<io::Error>) {
    while let Ok(mut story) = stories.recv_blocking() {
        while let Ok(newer) = stories.try_recv() {
            if newer.file_name != story.file_name
                && let Err(error) = save(&story)
                && troubles.send_blocking(error).is_err()
            {
                return;
            }
            story = newer;
        }
        if let Err(error) = save(&story)
            && troubles.send_blocking(error).is_err()
        {
            return;
        }
    }
}

pub fn new_file_name() -> StoryFileName {
    StoryFileName(format!(
        "{:016x}.json",
        RandomState::new().build_hasher().finish()
    ))
}

pub fn open_all() -> Result<(Vec<ShelvedStory>, Vec<StoryNotOpened>), io::Error> {
    let stories = folder()?.join("stories");
    fs::create_dir_all(&stories)?;

    let mut files = Vec::new();
    for file in fs::read_dir(stories)? {
        let file = file?;
        if file.path().extension().is_some_and(|kind| kind == "json") {
            files.push((file.metadata()?.modified()?, file));
        }
    }
    files.sort_by_key(|(saved, _)| std::cmp::Reverse(*saved));

    let mut shelf = Vec::new();
    let mut not_opened = Vec::new();
    for (_, file) in files {
        match open(&file.path()) {
            Ok(story) => shelf.push(ShelvedStory {
                file_name: StoryFileName(file.file_name().to_string_lossy().into_owned()),
                story,
            }),
            Err(error) => not_opened.push(error),
        }
    }
    Ok((shelf, not_opened))
}

pub fn folder() -> Result<PathBuf, io::Error> {
    env::var_os("APPDATA")
        .map(|app_data| PathBuf::from(app_data).join("Stage"))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Windows gave no APPDATA folder"))
}

fn open(path: &Path) -> Result<StoryFile, StoryNotOpened> {
    let not_read = |error| StoryNotOpened::NotRead {
        path: path.to_owned(),
        error,
    };

    let file = fs::read(path).map_err(not_read)?;
    match serde_json::from_slice(&file) {
        Ok(story) => Ok(story),
        Err(error) => {
            let kept = path.with_extension("json.unopened");
            fs::rename(path, &kept).map_err(not_read)?;
            Err(StoryNotOpened::SetAside { error, kept })
        }
    }
}

fn save(shelved: &ShelvedStory) -> Result<(), io::Error> {
    let stories = folder()?.join("stories");
    fs::create_dir_all(&stories)?;

    let new = stories.join(format!("{}.new", shelved.file_name.0));
    let mut file = File::create(&new)?;
    file.write_all(&serde_json::to_vec_pretty(&shelved.story)?)?;
    file.sync_all()?;
    drop(file);

    fs::rename(new, stories.join(&shelved.file_name.0))
}
