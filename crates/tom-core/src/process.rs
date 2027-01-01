use std::path::PathBuf;
use std::{env, io};

/// The file of this program. On Linux, an update puts a new file in its place while this process runs, and the path then says
/// that the old one is gone.
pub fn own_program() -> io::Result<PathBuf> {
    let program = env::current_exe()?;
    let replaced = program.to_str().and_then(|path| path.strip_suffix(" (deleted)")).map(PathBuf::from);
    Ok(replaced.filter(|file| file.is_file()).unwrap_or(program))
}

/// Ends this process without taking anything down first. The frameworks for the graphics processor sometimes crash while
/// they are taken down, and nobody needs that.
pub fn end_at_once() -> ! {
    // SAFETY: it takes no pointers and never returns.
    unsafe { libc::_exit(0) }
}
