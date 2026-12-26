use std::{
    fs, io,
    path::{Path, PathBuf},
};

use gpui::{Context, PathPromptOptions};
use serde::{Deserialize, Serialize};

use crate::{
    model_system::Order,
    stage::{Model, ModelCondition, Stage, Trouble},
    story_file::folder,
};

#[derive(Serialize, Deserialize)]
struct Remembered {
    model: PathBuf,
}

pub fn choose_model(stage: &mut Stage, cx: &mut Context<Stage>) {
    if let Some(Model {
        condition:
            ModelCondition::Loading { .. }
            | ModelCondition::Replying { .. }
            | ModelCondition::LeavingStory,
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
            Ok(Ok(Some(paths))) => paths.into_iter().next().ok_or(None),
            Ok(Ok(None)) => Err(None),
            Ok(Err(error)) => Err(Some(error.to_string())),
            Err(error) => Err(Some(error.to_string())),
        };
        stage
            .update(cx, |stage, cx| {
                match picked {
                    Ok(path) => {
                        if let Err(error) = remember(&path) {
                            stage.trouble = Some(Trouble::ModelNotRemembered(error));
                        }
                        load(stage, path);
                    }
                    Err(Some(error)) => stage.trouble = Some(Trouble::FilePicker(error)),
                    Err(None) => {}
                }
                cx.notify();
            })
            .ok();
    })
    .detach();
}

pub fn load(stage: &mut Stage, path: PathBuf) {
    if stage
        .orders
        .try_send(Order::LoadModel(path.clone()))
        .is_ok()
    {
        stage.trouble = None;
        stage.model = Some(Model {
            path,
            condition: ModelCondition::Loading { percent: 0 },
        });
    }
}

pub fn remembered() -> Result<PathBuf, io::Error> {
    let file = fs::read(folder()?.join("model.json"))?;
    let remembered: Remembered = serde_json::from_slice(&file)?;
    Ok(remembered.model)
}

fn remember(model: &Path) -> Result<(), io::Error> {
    let folder = folder()?;
    fs::create_dir_all(&folder)?;
    let remembered = serde_json::to_vec_pretty(&Remembered {
        model: model.to_owned(),
    })?;
    fs::write(folder.join("model.json"), remembered)
}
