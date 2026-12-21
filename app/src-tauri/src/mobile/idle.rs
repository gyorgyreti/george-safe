//! Androidon a zárolást a képernyő kikapcsolása és az alkalmazás háttérbe kerülése intézi.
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
