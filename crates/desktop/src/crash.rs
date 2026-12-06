//! Crash diagnostics for the desktop shell.

use std::{fs, io::Write as _, panic::PanicHookInfo, path::PathBuf};

use directories::ProjectDirs;

/// The crash log is rotated once it grows past this size.
const MAX_LOG_BYTES: u64 = 512 * 1024;

/// Records panics on disk before the process dies.
///
/// The Windows binary has no console, so a panic that unwinds out of the GPUI
/// event loop closes the window without leaving any diagnostic behind.
pub(crate) fn install_panic_log() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write_report(info);
        previous(info);
    }));
}

fn write_report(info: &PanicHookInfo<'_>) {
    let Some(path) = log_path() else { return };
    if let Some(directory) = path.parent()
        && fs::create_dir_all(directory).is_err()
    {
        return;
    }
    if fs::metadata(&path).is_ok_and(|metadata| metadata.len() > MAX_LOG_BYTES) {
        let _ = fs::remove_file(&path);
    }
    let Ok(mut log) = fs::OpenOptions::new().create(true).append(true).open(&path) else {
        return;
    };
    let location = info.location().map_or_else(
        || "unknown location".to_owned(),
        |location| {
            format!(
                "{}:{}:{}",
                location.file(),
                location.line(),
                location.column()
            )
        },
    );
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("unnamed");
    let _ = writeln!(
        log,
        "--- restazy panic ---\nversion: {}\nprofile: {}\nthread: {name}\nlocation: {location}\nmessage: {}\nbacktrace:\n{}\n",
        env!("CARGO_PKG_VERSION"),
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        message(info),
        std::backtrace::Backtrace::force_capture(),
    );
}

fn message(info: &PanicHookInfo<'_>) -> String {
    let payload = info.payload();
    payload
        .downcast_ref::<&str>()
        .map(|message| (*message).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "<non-string panic payload>".to_owned())
}

fn log_path() -> Option<PathBuf> {
    ProjectDirs::from("dev", "Restazy", "Restazy")
        .map(|directories| directories.data_local_dir().join("crash.log"))
}
