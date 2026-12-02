use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};

use rune_launcher::model::data_location::{PRODUCT_NAME, default_data_directory};

pub const HISTORY_FILE_NAME: &str = "clipboard_history.tsv";
pub const USAGE_FILE_NAME: &str = "launch_usage.tsv";
pub const FAVORITES_FILE_NAME: &str = "favorites.txt";
pub const PAYLOAD_DIRECTORY_NAME: &str = "clipboard_payloads";
pub const INSTANCE_LOCK_FILE_NAME: &str = "instance.lock";
pub const LOCK_HOLDER_TEXT_LENGTH_MAX: u64 = 64;

pub struct InstanceLock {
    pub file: fs::File,
    pub path: PathBuf,
}

impl InstanceLock {
    pub fn release(self) {
        assert!(self.path.is_absolute(), "the lock path is absolute");
        if let Err(error) = self.file.unlock() {
            write_standard_error(&format!("cannot unlock {}: {error}", self.path.display()));
        }
        assert!(
            self.path.ends_with(INSTANCE_LOCK_FILE_NAME),
            "the lock file has its name"
        );
    }
}

fn lock_holder_text(file: &mut fs::File) -> String {
    let mut text = String::new();
    let read = std::io::Read::read_to_string(
        &mut std::io::Read::take(&mut *file, LOCK_HOLDER_TEXT_LENGTH_MAX),
        &mut text,
    );
    let holder = match read {
        Ok(_) if !text.trim().is_empty() => text.trim().to_owned(),
        _ => "unknown".to_owned(),
    };
    assert!(!holder.is_empty(), "a holder has a name");
    assert!(holder.len() <= 64, "a holder name is short");
    holder
}

pub fn lock_instance(root: &Path) -> Result<InstanceLock, String> {
    assert!(root.is_absolute(), "the data directory is absolute");
    let path = root.join(INSTANCE_LOCK_FILE_NAME);
    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(|error| format!("cannot open {}: {error}", path.display()))?;
    match file.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => {
            return Err(format!(
                "another {PRODUCT_NAME} (process {}) uses the data directory {}",
                lock_holder_text(&mut file),
                root.display()
            ));
        }
        Err(fs::TryLockError::Error(error)) => {
            return Err(format!("cannot lock {}: {error}", path.display()));
        }
    }
    let recorded = file
        .set_len(0)
        .and_then(|()| writeln!(file, "{}", std::process::id()));
    if let Err(error) = recorded {
        write_standard_error(&format!(
            "cannot record the process in {}: {error}",
            path.display()
        ));
    }
    assert!(
        path.starts_with(root),
        "the lock lives in the data directory"
    );
    Ok(InstanceLock { file, path })
}

pub enum FileOperation {
    Write { path: PathBuf, bytes: Vec<u8> },
    Remove { path: PathBuf },
}

pub struct DataDirectory {
    pub root: PathBuf,
    pub payload_directory: PathBuf,
    pub custom_location: bool,
    writer: Sender<FileOperation>,
}

pub fn write_standard_error(message: &str) {
    assert!(!message.is_empty(), "a diagnostic line has text");
    assert!(!message.ends_with('\n'), "the function adds the line break");
    let mut standard_error = std::io::stderr();
    if writeln!(standard_error, "{message}").is_err() {
        std::process::abort();
    }
}

pub fn value_or_report<T>(result: std::io::Result<T>, operation: &str, path: &Path) -> Option<T> {
    assert!(!operation.is_empty(), "a failed operation has a name");
    match result {
        Ok(value) => Some(value),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            assert!(!error.to_string().is_empty(), "an error has a description");
            write_standard_error(&format!("{operation} {}: {error}", path.display()));
            None
        }
    }
}

fn perform(operation: FileOperation) {
    match operation {
        FileOperation::Write { path, bytes } => {
            assert!(path.is_absolute(), "a write path is absolute");
            let staging = path.with_extension("staging");
            let result = fs::write(&staging, &bytes).and_then(|()| fs::rename(&staging, &path));
            if let Err(error) = result {
                write_standard_error(&format!("cannot write {}: {error}", path.display()));
            }
        }
        FileOperation::Remove { path } => {
            assert!(path.is_absolute(), "a removal path is absolute");
            if path.exists()
                && let Err(error) = fs::remove_file(&path)
            {
                write_standard_error(&format!("cannot remove {}: {error}", path.display()));
            }
        }
    }
}

fn start_writer() -> Sender<FileOperation> {
    let (sender, receiver) = channel::<FileOperation>();
    let spawned = std::thread::Builder::new()
        .name("rune_launcher.data_directory".to_owned())
        .spawn(move || {
            for operation in receiver {
                perform(operation);
            }
        });
    assert!(spawned.is_ok(), "the writer thread starts");
    assert!(
        spawned
            .as_ref()
            .is_ok_and(|handle| handle.thread().name().is_some()),
        "named"
    );
    sender
}

impl DataDirectory {
    pub fn open(path: Option<&str>) -> Result<DataDirectory, String> {
        let root = if let Some(path) = path {
            PathBuf::from(path)
        } else {
            let home = std::env::var("HOME").map_err(|error| format!("HOME: {error}"))?;
            default_data_directory(Path::new(&home))
        };
        let payload_directory = root.join(PAYLOAD_DIRECTORY_NAME);
        fs::create_dir_all(&payload_directory)
            .map_err(|error| format!("cannot create {}: {error}", payload_directory.display()))?;
        assert!(root.is_absolute(), "the data directory is absolute");
        assert!(
            payload_directory.starts_with(&root),
            "payloads live in the data directory"
        );
        Ok(DataDirectory {
            root,
            payload_directory,
            custom_location: path.is_some(),
            writer: start_writer(),
        })
    }

    pub fn file(&self, name: &str) -> PathBuf {
        assert!(!name.is_empty(), "a data file has a plain name");
        assert!(!name.contains('/'), "a data file has a plain name");
        let path = self.root.join(name);
        assert!(
            path.starts_with(&self.root),
            "a data file is in the data directory"
        );
        path
    }

    pub fn payload_path(&self, digest: u64, extension: &str) -> PathBuf {
        assert!(!extension.is_empty(), "a payload file has an extension");
        let path = self
            .payload_directory
            .join(format!("{digest:016x}.{extension}"));
        assert!(
            path.starts_with(&self.payload_directory),
            "a payload is in its directory"
        );
        path
    }

    pub fn read_text(path: &Path) -> Option<String> {
        assert!(path.is_absolute(), "a read path is absolute");
        let bytes = Self::read_bytes(path)?;
        let text = String::from_utf8_lossy(&bytes).into_owned();
        assert!(text.len() >= bytes.len() / 4, "decoding keeps the text");
        Some(text)
    }

    pub fn read_bytes(path: &Path) -> Option<Vec<u8>> {
        assert!(path.is_absolute(), "a read path is absolute");
        if !path.exists() {
            return None;
        }
        match fs::read(path) {
            Ok(bytes) => {
                assert!(path.is_file(), "the bytes come from a file");
                Some(bytes)
            }
            Err(error) => {
                write_standard_error(&format!("cannot read {}: {error}", path.display()));
                None
            }
        }
    }

    pub fn write_in_background(&self, bytes: Vec<u8>, path: PathBuf) {
        assert!(
            path.starts_with(&self.root),
            "writes stay in the data directory"
        );
        assert!(path.is_absolute(), "a write path is absolute");
        if self
            .writer
            .send(FileOperation::Write { path, bytes })
            .is_err()
        {
            write_standard_error("the data directory writer stopped");
        }
    }

    pub fn remove_in_background(&self, path: PathBuf) {
        assert!(
            path.starts_with(&self.root),
            "removals stay in the data directory"
        );
        assert!(path.is_absolute(), "a removal path is absolute");
        if self.writer.send(FileOperation::Remove { path }).is_err() {
            write_standard_error("the data directory writer stopped");
        }
    }
}
