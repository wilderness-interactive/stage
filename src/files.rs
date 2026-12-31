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
    Replace,
    Copy,
    Lock,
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
                let act = match act {
                    FileAct::MakeFolder => "make the folder",
                    FileAct::LookInFolder => "look in the folder",
                    FileAct::Read => "read",
                    FileAct::Write => "write",
                    FileAct::Replace => "replace the old file with",
                    FileAct::Copy => "copy",
                    FileAct::Lock => "lock",
                };
                write!(f, "Stage could not {act} {}: {error}", path.display())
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

pub fn folder_in_stage(name: &str) -> Result<PathBuf, FileError> {
    let folder = stage_folder()?.join(name);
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
    fs::rename(from, to).map_err(|error| failed(FileAct::Replace, from, error))
}

pub fn copy(from: &Path, to: &Path) -> Result<(), FileError> {
    fs::copy(from, to)
        .map(|_| ())
        .map_err(|error| failed(FileAct::Copy, from, error))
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
