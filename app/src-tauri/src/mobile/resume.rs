//! Androidon nincs beépített frissítő, így nincs mit átvinni az újraindításon.
pub fn take(_vault_id: &str) -> Option<zeroize::Zeroizing<Vec<u8>>> {
    None
}
pub fn clear() {}
