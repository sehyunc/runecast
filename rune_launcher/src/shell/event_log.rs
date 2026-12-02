use crate::shell::data_directory::write_standard_error;
use crate::shell::system_services::uptime_milliseconds;
use rune_launcher::model::diagnostics_report::{
    EVENT_LOG_FILE_NAME, PREVIOUS_EVENT_LOG_FILE_NAME, rotation_required,
};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct RotatingLog {
    file: File,
    path: PathBuf,
    byte_count: u64,
}

impl RotatingLog {
    pub fn open(path: PathBuf) -> Option<RotatingLog> {
        assert!(path.is_absolute(), "the default event log path is absolute");
        assert!(
            path.ends_with(EVENT_LOG_FILE_NAME),
            "the default event log has its name"
        );
        let opened = OpenOptions::new().create(true).append(true).open(&path);
        match opened.and_then(|file| file.metadata().map(|metadata| (file, metadata.len()))) {
            Ok((file, byte_count)) => Some(RotatingLog {
                file,
                path,
                byte_count,
            }),
            Err(error) => {
                write_standard_error(&format!("cannot open {}: {error}", path.display()));
                None
            }
        }
    }

    fn previous_path(&self) -> PathBuf {
        let previous = self.path.with_file_name(PREVIOUS_EVENT_LOG_FILE_NAME);
        assert!(previous != self.path, "the earlier file has its own name");
        assert!(previous.is_absolute(), "the earlier file path is absolute");
        previous
    }

    fn rotate(&mut self) {
        let previous = self.previous_path();
        let rotated = std::fs::rename(&self.path, &previous).and_then(|()| {
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)
        });
        match rotated {
            Ok(file) => {
                self.file = file;
                self.byte_count = 0;
            }
            Err(error) => {
                write_standard_error(&format!("cannot rotate {}: {error}", self.path.display()));
                self.byte_count = 0;
            }
        }
        assert!(self.path.is_absolute(), "the log path is absolute");
        assert_eq!(self.byte_count, 0, "a rotated log starts empty");
    }

    fn write_line(&mut self, line: &str) {
        assert!(!line.contains('\n'), "a line is one line");
        let line_byte_count = u64::try_from(line.len() + 1).unwrap_or(u64::MAX);
        if rotation_required(self.byte_count, line_byte_count) {
            self.rotate();
        }
        if writeln!(self.file, "{line}").is_ok() {
            self.byte_count = self.byte_count.saturating_add(line_byte_count);
        } else {
            write_standard_error("cannot append to the default event log");
        }
        assert!(
            self.byte_count > 0 || line.is_empty(),
            "a written line counts"
        );
    }
}

pub struct EventLog {
    option_file: Option<File>,
    default_log: Option<RotatingLog>,
}

fn open_option_file(path: &str, truncate: bool) -> Option<File> {
    assert!(path.starts_with('/'), "the event log path is absolute");
    let opened = if truncate {
        File::create(path)
    } else {
        OpenOptions::new().create(true).append(true).open(path)
    };
    match opened {
        Ok(file) => {
            assert!(Path::new(path).exists(), "the event log exists");
            Some(file)
        }
        Err(error) => {
            write_standard_error(&format!("cannot open the event log {path}: {error}"));
            assert!(!path.is_empty(), "a failed path has text");
            None
        }
    }
}

impl EventLog {
    fn open(path: Option<&str>, truncate: bool, default_path: PathBuf) -> Option<EventLog> {
        let log = EventLog {
            option_file: path.and_then(|path| open_option_file(path, truncate)),
            default_log: RotatingLog::open(default_path),
        };
        assert!(
            log.option_file.is_none() || path.is_some(),
            "an option file needs an option"
        );
        if log.option_file.is_none() && log.default_log.is_none() {
            return None;
        }
        assert!(
            log.default_log.is_some() || path.is_some(),
            "a log has a file"
        );
        Some(log)
    }

    pub fn create(path: Option<&str>, default_path: PathBuf) -> Option<EventLog> {
        assert!(
            default_path.is_absolute(),
            "the default log path is absolute"
        );
        assert!(
            path.is_none_or(|text| text.starts_with('/')),
            "an option path is absolute"
        );
        Self::open(path, true, default_path)
    }

    pub fn append(path: Option<&str>, default_path: PathBuf) -> Option<EventLog> {
        assert!(
            default_path.is_absolute(),
            "the default log path is absolute"
        );
        assert!(
            path.is_none_or(|text| text.starts_with('/')),
            "an option path is absolute"
        );
        Self::open(path, false, default_path)
    }

    pub fn record(&mut self, event: &str, detail: &str) {
        assert!(!event.is_empty(), "an event is one field");
        assert!(!event.contains('\t'), "an event is one field");
        let line = format!("{:.3}\t{event}\t{detail}", uptime_milliseconds()).replace('\n', " ");
        assert!(line.split('\t').count() >= 3, "a line has three fields");
        if let Some(file) = self.option_file.as_mut()
            && writeln!(file, "{line}").is_err()
        {
            write_standard_error("cannot append to the event log");
        }
        if let Some(default_log) = self.default_log.as_mut() {
            default_log.write_line(&line);
        }
    }
}

pub fn record_event(log: &mut Option<EventLog>, event: &str, detail: &str) {
    assert!(!event.is_empty(), "an event has a name");
    assert!(!detail.contains('\t'), "a detail is one field");
    if let Some(log) = log.as_mut() {
        log.record(event, detail);
    }
}
