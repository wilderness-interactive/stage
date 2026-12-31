use std::{
    env, fmt,
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Write},
    path::{Path, PathBuf},
};

pub enum FileError {
    NoAppDataFolder,
    Failed {
        act: FileAct,
        path: PathBuf,
        error: io::Error,
    },
}

pub enum FileAct {
    MakeFolder,
    LookInFolder,
    Read,
    Write,
    MoveTo(PathBuf),
    Lock,
}

pub enum StageFolder {
    Stories,
    Pictures,
}

pub enum Lock {
    Held(File),
    HeldByAnotherStage,
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileError::NoAppDataFolder => {
                f.write_str("Windows gave no APPDATA folder, which is where Stage keeps its files")
            }
            FileError::Failed { act, path, error } => {
                let path = path.display();
                f.write_str("Stage could not ")?;
                match act {
                    FileAct::MakeFolder => write!(f, "make the folder {path}")?,
                    FileAct::LookInFolder => write!(f, "look in the folder {path}")?,
                    FileAct::Read => write!(f, "read {path}")?,
                    FileAct::Write => write!(f, "write {path}")?,
                    FileAct::MoveTo(to) => write!(f, "move {path} to {}", to.display())?,
                    FileAct::Lock => write!(f, "lock {path}")?,
                }
                write!(f, ": {error}")
            }
        }
    }
}

pub fn stage_folder() -> Result<PathBuf, FileError> {
    let folder = env::var_os("APPDATA")
        .map(|app_data| PathBuf::from(app_data).join("Stage"))
        .ok_or(FileError::NoAppDataFolder)?;
    make_folder(&folder)?;
    Ok(folder)
}

pub fn folder_in_stage(folder: StageFolder) -> Result<PathBuf, FileError> {
    let folder = stage_folder()?.join(match folder {
        StageFolder::Stories => "stories",
        StageFolder::Pictures => "pictures",
    });
    make_folder(&folder)?;
    Ok(folder)
}

pub fn files_in(folder: &Path) -> Result<Vec<PathBuf>, FileError> {
    let failed = |error| failed(FileAct::LookInFolder, folder, error);
    let mut files = Vec::new();
    for file in fs::read_dir(folder).map_err(failed)? {
        files.push(file.map_err(failed)?.path());
    }
    Ok(files)
}

pub fn read(path: &Path) -> Result<Vec<u8>, FileError> {
    fs::read(path).map_err(|error| failed(FileAct::Read, path, error))
}

pub fn read_if_there(path: &Path) -> Result<Option<Vec<u8>>, FileError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(failed(FileAct::Read, path, error)),
    }
}

pub fn write(path: &Path, bytes: &[u8]) -> Result<(), FileError> {
    let failed = |error| failed(FileAct::Write, path, error);
    let mut file = File::create(path).map_err(failed)?;
    file.write_all(bytes).map_err(failed)?;
    file.sync_all().map_err(failed)
}

pub fn write_whole_then_replace(path: &Path, bytes: &[u8]) -> Result<(), FileError> {
    let mut new = path.as_os_str().to_owned();
    new.push(".new");
    let new = PathBuf::from(new);
    write(&new, bytes)?;
    rename(&new, path)
}

pub fn rename(from: &Path, to: &Path) -> Result<(), FileError> {
    fs::rename(from, to).map_err(|error| failed(FileAct::MoveTo(to.to_owned()), from, error))
}

pub fn add_line(path: &Path, line: &str) -> Result<(), FileError> {
    let failed = |error| failed(FileAct::Write, path, error);
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(failed)?;
    writeln!(file, "{line}").map_err(failed)
}

pub fn lock(path: &Path) -> Result<Lock, FileError> {
    let failed = |error| failed(FileAct::Lock, path, error);
    let file = File::create(path).map_err(failed)?;
    match file.try_lock() {
        Ok(()) => Ok(Lock::Held(file)),
        Err(TryLockError::WouldBlock) => Ok(Lock::HeldByAnotherStage),
        Err(TryLockError::Error(error)) => Err(failed(error)),
    }
}

fn make_folder(folder: &Path) -> Result<(), FileError> {
    fs::create_dir_all(folder).map_err(|error| failed(FileAct::MakeFolder, folder, error))
}

fn failed(act: FileAct, path: &Path, error: io::Error) -> FileError {
    FileError::Failed {
        act,
        path: path.to_owned(),
        error,
    }
}
