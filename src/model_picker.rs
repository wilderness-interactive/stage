use std::{
    fs, io,
    path::{Path, PathBuf},
};

use gpui::{Context, PathPromptOptions};
use serde::{Deserialize, Serialize};

use crate::{
    model_system::Order,
    play_system,
    stage::{Model, ModelCondition, Stage},
    story_file::folder,
    tokens::Percent,
    trouble::{FilePickerSaid, Trouble},
    trouble_log,
};

#[derive(Serialize, Deserialize)]
struct Remembered {
    model: PathBuf,
}

enum Picked {
    Model(PathBuf),
    Nothing,
    NotOpened(FilePickerSaid),
}

pub fn choose_model(stage: &mut Stage, cx: &mut Context<Stage>) {
    if let Some(Model {
        condition:
            ModelCondition::Loading(_) | ModelCondition::Replying { .. } | ModelCondition::LeavingStory,
        ..
    }) = stage.model
    {
        return;
    }

    let picker = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some("Choose a model".into()),
    });
    cx.spawn(async move |stage, cx| {
        let picked = match picker.await {
            Ok(Ok(Some(paths))) => match paths.into_iter().next() {
                Some(path) => Picked::Model(path),
                None => Picked::Nothing,
            },
            Ok(Ok(None)) => Picked::Nothing,
            Ok(Err(error)) => Picked::NotOpened(FilePickerSaid(error.to_string())),
            Err(error) => Picked::NotOpened(FilePickerSaid(error.to_string())),
        };
        stage
            .update(cx, |stage, cx| {
                match picked {
                    Picked::Model(path) => {
                        let remembered = remember(&path);
                        load(stage, path);
                        if let Err(error) = remembered {
                            trouble_log::raise(stage, Trouble::ModelNotRemembered(error));
                        }
                    }
                    Picked::Nothing => {}
                    Picked::NotOpened(said) => {
                        trouble_log::raise(stage, Trouble::FilePickerNotOpened(said));
                    }
                }
                cx.notify();
            })
            .ok(); // the window closed while the picker was open
    })
    .detach();
}

pub fn load(stage: &mut Stage, path: PathBuf) {
    match stage.orders.try_send(Order::LoadModel(path.clone())) {
        Ok(()) => {
            stage.trouble = None;
            stage.model = Some(Model {
                path,
                condition: ModelCondition::Loading(Percent(0)),
            });
        }
        Err(_) => play_system::model_thread_ended(stage),
    }
}

pub fn remembered() -> Result<Option<PathBuf>, io::Error> {
    let file = match fs::read(folder()?.join("model.json")) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let remembered: Remembered = serde_json::from_slice(&file)?;
    Ok(Some(remembered.model))
}

fn remember(model: &Path) -> Result<(), io::Error> {
    let folder = folder()?;
    fs::create_dir_all(&folder)?;
    let remembered = serde_json::to_vec_pretty(&Remembered {
        model: model.to_owned(),
    })?;
    fs::write(folder.join("model.json"), remembered)
}
