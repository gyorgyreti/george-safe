//! Merges two versions of the vault (the local one and the one on Drive).
//!
//! For each entry the version changed later wins. If the losing version's password
//! was different, it goes into the winner's history, so nothing is lost.
//! The tombstone of a permanently deleted entry overrides versions older than the tombstone.

use std::collections::BTreeMap;

use crate::model::{Entry, HistoryItem, VaultData, HISTORY_LIMIT};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MergeStats {
    /// Number of entries that came or were updated from the remote side
    pub from_remote: usize,
    /// Number of entries newer on the local side (to be uploaded to the remote one)
    pub from_local: usize,
    /// Changed on both sides, and the loser's password went into the history
    pub conflicts: usize,
}

impl MergeStats {
    pub fn changed_local(&self) -> bool {
        self.from_remote > 0
    }
}

pub fn merge(local: &VaultData, remote: &VaultData) -> (VaultData, MergeStats) {
    let mut stats = MergeStats::default();

    let mut tombstones: BTreeMap<String, i64> = local.tombstones.clone();
    for (id, t) in &remote.tombstones {
        let e = tombstones.entry(id.clone()).or_insert(*t);
        if *t > *e {
            *e = *t;
        }
    }

    let mut by_id: BTreeMap<&str, (Option<&Entry>, Option<&Entry>)> = BTreeMap::new();
    for e in &local.entries {
        by_id.entry(&e.id).or_default().0 = Some(e);
    }
    for e in &remote.entries {
        by_id.entry(&e.id).or_default().1 = Some(e);
    }

    let mut entries = Vec::with_capacity(by_id.len());
    // Keeps the local order, the new ones at the end.
    let order: Vec<&str> = local
        .entries
        .iter()
        .map(|e| e.id.as_str())
        .chain(remote.entries.iter().map(|e| e.id.as_str()).filter(|id| local.get(id).is_none()))
        .collect();

    for id in order {
        let (l, r) = by_id[id];
        let chosen: Entry = match (l, r) {
            (Some(l), None) => {
                stats.from_local += 1;
                l.clone()
            }
            (None, Some(r)) => {
                stats.from_remote += 1;
                r.clone()
            }
            (Some(l), Some(r)) => {
                if l == r {
                    l.clone()
                } else {
                    let (mut win, lose, remote_won) = if r.modified > l.modified { (r.clone(), l, true) } else { (l.clone(), r, false) };
                    if remote_won {
                        stats.from_remote += 1;
                    } else {
                        stats.from_local += 1;
                    }
                    win.last_used = l.last_used.max(r.last_used);
                    let mut conflict = false;
                    if lose.password != win.password && !lose.password.is_empty() {
                        let known = win.history.iter().any(|h| h.password == lose.password);
                        if !known {
                            win.history.insert(0, HistoryItem { password: lose.password.clone(), replaced: lose.modified });
                            conflict = true;
                        }
                    }
                    for h in &lose.history {
                        if h.password != win.password && !win.history.iter().any(|x| x.password == h.password) {
                            win.history.push(h.clone());
                        }
                    }
                    win.history.sort_by(|a, b| b.replaced.cmp(&a.replaced));
                    win.history.truncate(HISTORY_LIMIT);
                    // An old version that does not know the type drops the mark and the key history when saving:
                    // they are put back from the other side, whichever version is newer.
                    if win.kind.is_empty() {
                        win.kind = lose.kind.clone();
                    }
                    if win.is_keys() {
                        conflict |= crate::keys::merge_history(&mut win, lose);
                    }
                    if conflict {
                        stats.conflicts += 1;
                    }
                    win
                }
            }
            (None, None) => unreachable!(),
        };
        if let Some(t) = tombstones.get(&chosen.id) {
            if *t >= chosen.modified {
                continue;
            }
        }
        entries.push(chosen);
    }

    let shared = if remote.shared.modified > local.shared.modified { remote.shared.clone() } else { local.shared.clone() };

    (VaultData { entries, shared, tombstones }, stats)
}
