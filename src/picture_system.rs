use std::{
    hash::{BuildHasher, Hasher, RandomState},
    path::{Path, PathBuf},
};

use gpui::{Context, Image, ImageFormat};
use serde::{Deserialize, Serialize};

use crate::{
    file_picker::{Picked, pick_file},
    files::{self, FileError, StageFolder},
    play_system,
    stage::Stage,
    trouble::{PictureNotAdded, PictureSaid, Trouble},
    trouble_log,
};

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
    let folder = files::folder_in_stage(StageFolder::Pictures)?;
    let mut pictures: Vec<_> = files::files_in(&folder)?
        .iter()
        .filter(|path| is_named_as_a_picture(path))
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
                    Ok(Picked::File(path)) => match copy_onto_shelf(stage, &path, cx) {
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

fn copy_onto_shelf(
    stage: &mut Stage,
    from: &Path,
    cx: &Context<Stage>,
) -> Result<PictureFileName, PictureNotAdded> {
    let bytes = files::read(from).map_err(PictureNotAdded::NotCopied)?;
    let Some((kind, extension)) = kind_of_picture(&bytes) else {
        return Err(PictureNotAdded::NotAKindStageShows(from.to_owned()));
    };
    let picture = Image::from_bytes(kind, bytes);
    picture.to_image_data(cx.svg_renderer()).map_err(|error| {
        PictureNotAdded::NotReadAsAPicture {
            path: from.to_owned(),
            said: PictureSaid(format!("{error:#}")),
        }
    })?;

    let Some(shelf) = &mut stage.picture_shelf else {
        return Err(PictureNotAdded::NoPictureShelf);
    };
    let name = PictureFileName(format!(
        "{:016x}.{}",
        RandomState::new().build_hasher().finish(),
        extension.0
    ));
    put_on_shelf(shelf, name, &picture.bytes).map_err(PictureNotAdded::NotCopied)
}

struct Extension(&'static str);

fn kind_of_picture(bytes: &[u8]) -> Option<(ImageFormat, Extension)> {
    match bytes {
        [0xFF, 0xD8, 0xFF, ..] => Some((ImageFormat::Jpeg, Extension("jpg"))),
        [0x89, b'P', b'N', b'G', ..] => Some((ImageFormat::Png, Extension("png"))),
        [b'G', b'I', b'F', b'8', ..] => Some((ImageFormat::Gif, Extension("gif"))),
        [b'B', b'M', ..] => Some((ImageFormat::Bmp, Extension("bmp"))),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some((ImageFormat::Webp, Extension("webp"))),
        _ => None,
    }
}

fn is_named_as_a_picture(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        ["jpg", "jpeg", "png", "gif", "bmp", "webp"]
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
    })
}
