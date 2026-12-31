/// Ends this process without taking anything down first. The frameworks for the graphics processor sometimes crash while
/// they are taken down, and nobody needs that.
pub fn end_at_once() -> ! {
    // SAFETY: it takes no pointers and never returns.
    unsafe { libc::_exit(0) }
}
