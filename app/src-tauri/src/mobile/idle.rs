//! On Android, locking is handled by the screen turning off and the app going to the background.
pub fn system_idle_secs() -> Option<u64> {
    None
}
pub fn screen_locked() -> bool {
    false
}
#[allow(dead_code)]
pub fn mouse_left_down() -> Option<bool> {
    None
}

/// A moment to measure idle time from. `Instant` stands still while the phone sleeps, this goes on.
#[cfg(target_os = "android")]
#[derive(Clone, Copy)]
pub struct Moment(std::time::Duration);

#[cfg(target_os = "android")]
impl Moment {
    pub fn now() -> Self {
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: the clock exists on every Android, and `t` lives through the call.
        unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut t) };
        Self(std::time::Duration::new(t.tv_sec as u64, t.tv_nsec as u32))
    }
    pub fn elapsed(&self) -> std::time::Duration {
        Self::now().0.saturating_sub(self.0)
    }
}

#[cfg(not(target_os = "android"))]
pub use std::time::Instant as Moment;
