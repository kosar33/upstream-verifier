// =====================================================================================================================
// Copyright (c) 2026 Ilya <kosar.corp@gmail.com>
// SPDX-License-Identifier: AGPL-3.0-only
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as published by
// the Free Software Foundation, version 3.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.
// =====================================================================================================================

//! Deterministic sharding by wall-clock slot.
//!
//! A test job is stateless: the slot is derived from the current time so a
//! delayed or manually re-run job cannot silently test the same slice forever.

#[derive(Clone, Debug)]
pub struct ShardSelection {
    pub count: usize,
    pub models: Vec<String>,
}

pub fn select_shard(
    models: &[String],
    now_secs: u64,
    period_secs: u64,
    target_shards: usize,
    max_shard_size: usize,
) -> ShardSelection {
    if models.is_empty() {
        return ShardSelection {
            count: 0,
            models: Vec::new(),
        };
    }
    let target_shards = target_shards.max(1);
    let max_shard_size = max_shard_size.max(1);
    let minimum_for_cap = models.len().div_ceil(max_shard_size);
    let initial_count = target_shards.max(minimum_for_cap);
    let size = models.len().div_ceil(initial_count).max(1);
    let count = models.len().div_ceil(size).max(1);
    let index = ((now_secs / period_secs.max(1)) as usize) % count;
    let start = index * size;
    let end = (start + size).min(models.len());
    let selected = if start < models.len() {
        models[start..end].to_vec()
    } else {
        Vec::new()
    };
    ShardSelection {
        count,
        models: selected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("m{i}")).collect()
    }

    #[test]
    fn full_cycle_covers_every_model_once() {
        for n in [1usize, 6, 7, 41, 100] {
            let models = ids(n);
            let first = select_shard(&models, 0, 900, 8, 12);
            let mut seen = std::collections::BTreeSet::new();
            for slot in 0..first.count as u64 {
                let shard = select_shard(&models, slot * 900, 900, 8, 12);
                assert!(shard.models.len() <= 12, "n={n} shard too large");
                for model in shard.models {
                    assert!(seen.insert(model), "n={n} duplicate");
                }
            }
            assert_eq!(seen.len(), n, "n={n} incomplete cycle");
        }
    }
}
