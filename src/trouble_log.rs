use std::{
    fmt::Display,
    fs::{self, OpenOptions},
    io::{self, Write},
    panic,
    time::SystemTime,
};

use crate::{stage::Stage, story_file, trouble::Trouble};

pub fn raise(stage: &mut Stage, trouble: Trouble) {
    stage.trouble = Some(match write(&trouble) {
        Ok(()) => trouble,
        Err(error) => Trouble::NotLogged {
            trouble: Box::new(trouble),
            error,
        },
    });
}

pub fn write(happened: &impl Display) -> Result<(), io::Error> {
    let folder = story_file::folder()?;
    fs::create_dir_all(&folder)?;
    let seconds = match SystemTime::UNIX_EPOCH.elapsed() {
        Ok(since) => since.as_secs().cast_signed(),
        Err(before) => -before.duration().as_secs().cast_signed(),
    };
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join("stage.log"))?;
    writeln!(log, "[{seconds}] {happened}")
}

pub fn write_down_crashes() {
    let usual = panic::take_hook();
    panic::set_hook(Box::new(move |crash| {
        if let Err(error) = write(crash) {
            eprintln!("The crash could not be written to stage.log: {error}");
        }
        usual(crash);
    }));
}
