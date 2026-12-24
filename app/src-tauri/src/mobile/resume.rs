//! Android has no built-in updater, so there is nothing to carry over the restart.
pub fn take(_vault_id: &str) -> Option<zeroize::Zeroizing<Vec<u8>>> {
    None
}
pub fn clear() {}
