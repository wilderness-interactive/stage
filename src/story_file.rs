use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

use async_channel::{Receiver, Sender};
use serde::{Deserialize, Serialize};

use crate::{
    stage::{Luck, Padlock},
    turn::Message,
};

pub struct ShelvedStory {
    pub file_name: String,
    pub story: StoryFile,
}

#[derive(Serialize, Deserialize)]
pub struct StoryFile {
    pub character: String,
    pub vibe: String,
    pub story: Vec<Message>,
    pub you: String,
    pub direction: String,
    pub padlock: Padlock,
    #[serde(default)]
    pub luck: Luck,
}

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

pub fn new_file_name() -> String {
    let now = SystemTime::UNIX_EPOCH.elapsed().unwrap_or_default();
    format!("{}.json", now.as_millis())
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
                file_name: file.file_name().to_string_lossy().into_owned(),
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

    let new = stories.join(format!("{}.new", shelved.file_name));
    let mut file = File::create(&new)?;
    file.write_all(&serde_json::to_vec_pretty(&shelved.story)?)?;
    file.sync_all()?;
    drop(file);

    fs::rename(new, stories.join(&shelved.file_name))
}
