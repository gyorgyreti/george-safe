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
