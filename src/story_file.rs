use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    path::PathBuf,
    time::SystemTime,
};

use async_channel::{Receiver, Sender};
use serde::{Deserialize, Serialize};

use crate::{stage::Padlock, turn::Message};

#[derive(Serialize, Deserialize)]
pub struct StoryFile {
    pub character: String,
    pub vibe: String,
    pub story: Vec<Message>,
    pub you: String,
    pub direction: String,
    pub padlock: Padlock,
}

pub fn run(stories: Receiver<StoryFile>, troubles: Sender<io::Error>) {
    while let Ok(mut story) = stories.recv_blocking() {
        while let Ok(newer) = stories.try_recv() {
            story = newer;
        }
        if let Err(error) = save(&story)
            && troubles.send_blocking(error).is_err()
        {
            return;
        }
    }
}

pub enum StoryNotOpened {
    NotRead(io::Error),
    SetAside {
        error: serde_json::Error,
        kept: PathBuf,
    },
}

pub fn open() -> Result<Option<StoryFile>, StoryNotOpened> {
    let folder = folder().map_err(StoryNotOpened::NotRead)?;
    let saved = folder.join("story.json");

    let file = match fs::read(&saved) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(StoryNotOpened::NotRead(error)),
    };

    match serde_json::from_slice(&file) {
        Ok(story) => Ok(Some(story)),
        Err(error) => {
            let now = SystemTime::UNIX_EPOCH.elapsed().unwrap_or_default();
            let kept = folder.join(format!("story.unopened.{}.json", now.as_secs()));
            fs::rename(saved, &kept).map_err(StoryNotOpened::NotRead)?;
            Err(StoryNotOpened::SetAside { error, kept })
        }
    }
}

pub fn folder() -> Result<PathBuf, io::Error> {
    env::var_os("APPDATA")
        .map(|app_data| PathBuf::from(app_data).join("Stage"))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Windows gave no APPDATA folder"))
}

fn save(story: &StoryFile) -> Result<(), io::Error> {
    let folder = folder()?;
    fs::create_dir_all(&folder)?;

    let new = folder.join("story.new.json");
    let mut file = File::create(&new)?;
    file.write_all(&serde_json::to_vec_pretty(story)?)?;
    file.sync_all()?;
    drop(file);

    fs::rename(new, folder.join("story.json"))
}
