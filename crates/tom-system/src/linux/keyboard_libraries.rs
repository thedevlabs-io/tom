//! The toolkit of the window reads the keyboard with two libraries that some desktops don't have. Without them it would
//! crash, so Tom brings a copy.

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use tom_core::resources;

const WANTED: &str = "libxkbcommon-x11.so.0";
/// The ones that the wanted one needs come first. They only work with each other if they have the same version.
const BROUGHT: [&str; 3] = ["libxkbcommon.so.0", "libxcb-xkb.so.1", WANTED];

/// The toolkit then finds them under their names, because they are already in memory.
pub fn load() {
    if !open(Path::new(WANTED)) {
        let folder = resources::folder().join("keyboard");
        for library in BROUGHT {
            open(&folder.join(library));
        }
    }
}

fn open(library: &Path) -> bool {
    let Ok(library) = CString::new(library.as_os_str().as_bytes()) else { return false };
    // SAFETY: the name is a C string, and these libraries do nothing when they are loaded.
    !unsafe { libc::dlopen(library.as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL) }.is_null()
}
