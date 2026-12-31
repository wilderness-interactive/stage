use std::{
    fs,
    hash::{BuildHasher, Hasher, RandomState},
    io,
    path::{Path, PathBuf},
};

use gpui::Context;
use serde::{Deserialize, Serialize};

use crate::{
    file_picker::{Picked, pick_file},
    play_system,
    stage::Stage,
    story_file::folder,
    trouble::Trouble,
    trouble_log,
};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct PictureFileName(pub String);

pub struct PictureShelf {
    pub folder: PathBuf,
    pub pictures: Vec<PictureFileName>,
}

impl PictureShelf {
    pub fn path(&self, picture: &PictureFileName) -> PathBuf {
        self.folder.join(&picture.0)
    }
}

pub fn open_shelf() -> Result<PictureShelf, io::Error> {
    let folder = folder()?.join("pictures");
    fs::create_dir_all(&folder)?;

    let mut pictures = Vec::new();
    for file in fs::read_dir(&folder)? {
        pictures.push(PictureFileName(
            file?.file_name().to_string_lossy().into_owned(),
        ));
    }
    pictures.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(PictureShelf { folder, pictures })
}

pub fn put_on_shelf(
    shelf: &mut PictureShelf,
    picture: PictureFileName,
    bytes: &[u8],
) -> Result<PictureFileName, io::Error> {
    fs::write(shelf.path(&picture), bytes)?;
    if !shelf.pictures.contains(&picture) {
        shelf.pictures.push(picture.clone());
    }
    Ok(picture)
}

pub fn hang(stage: &mut Stage, picture: Option<PictureFileName>, cx: &mut Context<Stage>) {
    stage.picture = picture;
    play_system::save(stage, cx);
    cx.notify();
}

pub fn add_picture(cx: &mut Context<Stage>) {
    let picked = pick_file("Choose a picture", cx);
    cx.spawn(async move |stage, cx| {
        let picked = picked.await;
        stage
            .update(cx, |stage, cx| match picked {
                Picked::File(path) => match copy_onto_shelf(stage, &path) {
                    Ok(picture) => hang(stage, Some(picture), cx),
                    Err(error) => {
                        trouble_log::raise(stage, Trouble::PictureNotAdded { path, error });
                        cx.notify();
                    }
                },
                Picked::Nothing => {}
                Picked::NotOpened(said) => {
                    trouble_log::raise(stage, Trouble::FilePickerNotOpened(said));
                    cx.notify();
                }
            })
            .ok(); // the window closed while the picker was open
    })
    .detach();
}

fn copy_onto_shelf(stage: &mut Stage, from: &Path) -> Result<PictureFileName, io::Error> {
    let kind = from
        .extension()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "it has no file type"))?;
    let picture = PictureFileName(format!(
        "{:016x}.{}",
        RandomState::new().build_hasher().finish(),
        kind.to_string_lossy()
    ));
    fs::copy(from, stage.picture_shelf.path(&picture))?;
    stage.picture_shelf.pictures.push(picture.clone());
    Ok(picture)
}
