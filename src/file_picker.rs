use std::path::PathBuf;

use gpui::{Context, PathPromptOptions};

use crate::{
    stage::Stage,
    trouble::{FilePickerError, WindowSaid},
};

pub enum Picked {
    File(PathBuf),
    Nothing,
}

pub fn pick_file(
    prompt: &'static str,
    cx: &Context<Stage>,
) -> impl Future<Output = Result<Picked, FilePickerError>> + use<> {
    let picker = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(prompt.into()),
    });
    async move {
        let paths = picker
            .await
            .map_err(|_| FilePickerError::ClosedWithoutAnAnswer)?
            .map_err(|error| FilePickerError::NotOpened(WindowSaid(format!("{error:#}"))))?;
        Ok(match paths.and_then(|paths| paths.into_iter().next()) {
            Some(path) => Picked::File(path),
            None => Picked::Nothing,
        })
    }
}
