use gpui::Context;
use serde::{Deserialize, Serialize};

use crate::{
    file_picker::{Picked, pick_file},
    files::{self, FileAct, FileError},
    model_system::Order,
    play_system,
    stage::{Model, ModelCondition, ModelPath, Stage},
    tokens::Percent,
    trouble::{RememberedModelError, Trouble},
    trouble_log,
};

const REMEMBERED: &str = "model.json";

#[derive(Serialize, Deserialize)]
struct Remembered {
    model: ModelPath,
}

pub fn choose_model(cx: &mut Context<Stage>) {
    let picked = pick_file("Choose a model", cx);
    cx.spawn(async move |stage, cx| {
        let picked = picked.await;
        stage
            .update(cx, |stage, cx| {
                match picked {
                    Ok(Picked::File(path)) => {
                        let path = ModelPath(path);
                        let remembered = remember(&path);
                        load(stage, path, cx);
                        if let Err(error) = remembered {
                            trouble_log::raise(stage, Trouble::ModelNotRemembered(error));
                        }
                    }
                    Ok(Picked::Nothing) => {}
                    Err(error) => trouble_log::raise(stage, Trouble::FilePickerNotOpened(error)),
                }
                cx.notify();
            })
            .ok(); // the window closed while the picker was open
    })
    .detach();
}

pub fn load(stage: &mut Stage, path: ModelPath, cx: &mut Context<Stage>) {
    play_system::leave_the_model(stage, cx);
    match stage.orders.try_send(Order::LoadModel(path.clone())) {
        Ok(()) => {
            stage.troubles.clear();
            stage.model = Some(Model {
                path,
                condition: ModelCondition::Loading(Percent(0)),
            });
        }
        Err(_) => play_system::model_thread_ended(stage, cx),
    }
}

pub fn remembered() -> Result<Option<ModelPath>, RememberedModelError> {
    let path = files::stage_folder()
        .map_err(RememberedModelError::NotRead)?
        .join(REMEMBERED);
    if !path.exists() {
        return Ok(None);
    }
    let file = files::read(&path).map_err(RememberedModelError::NotRead)?;
    let remembered: Remembered =
        serde_json::from_slice(&file).map_err(RememberedModelError::NotUnderstood)?;
    Ok(Some(remembered.model))
}

fn remember(model: &ModelPath) -> Result<(), FileError> {
    let path = files::stage_folder()?.join(REMEMBERED);
    let remembered = serde_json::to_vec_pretty(&Remembered {
        model: model.clone(),
    })
    .map_err(|error| FileError::Failed {
        act: FileAct::Write,
        path: path.clone(),
        error: error.into(),
    })?;
    files::write_whole_then_replace(&path, &remembered)
}
