use std::path::PathBuf;
use std::time::Duration;
use std::{env, io, thread};

/// The file of this program. On Linux, an update puts a new file in its place while this process runs, and the path then says
/// that the old one is gone.
pub fn own_program() -> io::Result<PathBuf> {
    let program = env::current_exe()?;
    let replaced = program.to_str().and_then(|path| path.strip_suffix(" (deleted)")).map(PathBuf::from);
    Ok(replaced.filter(|file| file.is_file()).unwrap_or(program))
}

/// The place of this program that is still right after a restart, for everybody who starts Tom later. An AppImage runs from a
/// folder that is gone then. Its variables also reach every program that it starts, so they may be those of another app.
pub fn lasting_program() -> io::Result<PathBuf> {
    let program = own_program()?;
    let is_appimage = env::var_os("APPDIR").is_some_and(|folder| program.starts_with(folder));
    Ok(env::var_os("APPIMAGE").filter(|_| is_appimage).map_or(program, PathBuf::from))
}

/// Ends this process without taking anything down first. The frameworks for the graphics processor sometimes crash while
/// they are taken down, and nobody needs that.
pub fn end_at_once() -> ! {
    // SAFETY: it takes no pointers and never returns.
    unsafe { libc::_exit(0) }
}

/// Ends this process if it is still there by then. Whatever it waits for may hang.
pub fn end_after(limit: Duration) {
    thread::spawn(move || {
        thread::sleep(limit);
        // SAFETY: it takes no pointers and never returns.
        unsafe { libc::_exit(2) }
    });
}
