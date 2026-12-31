use std::path::PathBuf;

use gpui::{Context, PathPromptOptions};

use crate::{stage::Stage, trouble::FilePickerSaid};

pub enum Picked {
    File(PathBuf),
    Nothing,
    NotOpened(FilePickerSaid),
}

pub fn pick_file(
    prompt: &'static str,
    cx: &Context<Stage>,
) -> impl Future<Output = Picked> + use<> {
    let picker = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(prompt.into()),
    });
    async move {
        match picker.await {
            Ok(Ok(Some(paths))) => match paths.into_iter().next() {
                Some(path) => Picked::File(path),
                None => Picked::Nothing,
            },
            Ok(Ok(None)) => Picked::Nothing,
            Ok(Err(error)) => Picked::NotOpened(FilePickerSaid(error.to_string())),
            Err(error) => Picked::NotOpened(FilePickerSaid(error.to_string())),
        }
    }
}
