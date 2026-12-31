use std::{
    hash::{BuildHasher, Hasher, RandomState},
    path::{Path, PathBuf},
};

use gpui::Context;
use serde::{Deserialize, Serialize};

use crate::{
    file_picker::{Picked, pick_file},
    files::{self, FileError},
    play_system,
    stage::Stage,
    trouble::{PictureNotAdded, Trouble},
    trouble_log,
};

const KINDS_OF_PICTURE: [&str; 6] = ["jpg", "jpeg", "png", "webp", "gif", "bmp"];

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct PictureFileName(pub String);

pub struct PictureShelf {
    folder: PathBuf,
    pub pictures: Vec<PictureFileName>,
}

impl PictureShelf {
    pub fn path(&self, picture: &PictureFileName) -> PathBuf {
        self.folder.join(&picture.0)
    }
}

pub fn open_shelf() -> Result<PictureShelf, FileError> {
    let folder = files::folder_in_stage("pictures")?;
    let mut pictures: Vec<_> = files::files_in(&folder)?
        .iter()
        .filter(|path| is_a_picture(path))
        .filter_map(|path| path.file_name())
        .map(|name| PictureFileName(name.to_string_lossy().into_owned()))
        .collect();
    pictures.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(PictureShelf { folder, pictures })
}

pub fn put_on_shelf(
    shelf: &mut PictureShelf,
    picture: PictureFileName,
    bytes: &[u8],
) -> Result<PictureFileName, FileError> {
    files::write(&shelf.path(&picture), bytes)?;
    if !shelf.pictures.contains(&picture) {
        shelf.pictures.push(picture.clone());
    }
    Ok(picture)
}

pub fn hang(stage: &mut Stage, picture: Option<PictureFileName>, cx: &mut Context<Stage>) {
    stage.story.picture = picture;
    play_system::save(stage, cx);
    cx.notify();
}

pub fn add_picture(cx: &mut Context<Stage>) {
    let picked = pick_file("Choose a picture", cx);
    cx.spawn(async move |stage, cx| {
        let picked = picked.await;
        stage
            .update(cx, |stage, cx| {
                match picked {
                    Ok(Picked::File(path)) => match copy_onto_shelf(stage, &path) {
                        Ok(picture) => {
                            stage
                                .troubles
                                .retain(|trouble| !matches!(trouble, Trouble::PictureNotAdded(_)));
                            hang(stage, Some(picture), cx);
                        }
                        Err(error) => trouble_log::raise(stage, Trouble::PictureNotAdded(error)),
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

fn copy_onto_shelf(stage: &mut Stage, from: &Path) -> Result<PictureFileName, PictureNotAdded> {
    let Some(kind) = kind_of_picture(from) else {
        return Err(PictureNotAdded::NotAPicture(from.to_owned()));
    };
    let Some(shelf) = &mut stage.picture_shelf else {
        return Err(PictureNotAdded::NoPictureShelf);
    };

    let picture = PictureFileName(format!(
        "{:016x}.{kind}",
        RandomState::new().build_hasher().finish()
    ));
    files::copy(from, &shelf.path(&picture)).map_err(PictureNotAdded::NotCopied)?;
    shelf.pictures.push(picture.clone());
    Ok(picture)
}

fn is_a_picture(path: &Path) -> bool {
    kind_of_picture(path).is_some()
}

fn kind_of_picture(path: &Path) -> Option<&'static str> {
    let kind = path.extension()?.to_str()?.to_lowercase();
    KINDS_OF_PICTURE.into_iter().find(|known| *known == kind)
}
