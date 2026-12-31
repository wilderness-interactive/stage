use std::hash::{BuildHasher, Hasher, RandomState};

use gpui::Context;
use serde::{Deserialize, Serialize};

use crate::{
    file_picker::{Picked, pick_file},
    files::{self, FileAct, FileError},
    model_system::Order,
    play_system::{self, StillRemembering},
    stage::{LoadId, Model, ModelCondition, ModelPath, Stage},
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
                    Ok(Picked::File(path)) => match play_system::leave_the_model(stage, cx) {
                        Ok(()) => {
                            let path = ModelPath(path);
                            let remembered = remember(&path);
                            load(stage, path, cx);
                            if let Err(error) = remembered {
                                trouble_log::raise(stage, Trouble::ModelNotRemembered(error));
                            }
                        }
                        Err(StillRemembering) => {
                            trouble_log::raise(stage, Trouble::StillRemembering);
                        }
                    },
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
    let load = LoadId(RandomState::new().build_hasher().finish());
    let order = Order::LoadModel {
        load,
        path: path.clone(),
    };
    match stage.orders.try_send(order) {
        Ok(()) => {
            trouble_log::clear_what_has_passed(stage);
            stage.troubles.retain(|trouble| {
                !matches!(
                    trouble,
                    Trouble::Model(_) | Trouble::RememberedModelNotRead(_)
                )
            });
            stage.model = Some(Model {
                load,
                path,
                condition: ModelCondition::Loading(Percent::NONE),
            });
        }
        Err(_) => play_system::model_thread_ended(stage, cx),
    }
}

pub fn remembered() -> Result<Option<ModelPath>, RememberedModelError> {
    let path = files::stage_folder()
        .map_err(RememberedModelError::NotRead)?
        .join(REMEMBERED);
    let Some(file) = files::read_if_there(&path).map_err(RememberedModelError::NotRead)? else {
        return Ok(None);
    };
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
