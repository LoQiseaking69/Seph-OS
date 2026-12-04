//! Per-process memory-region reference backend with a global quota.
//!
//! Regions are host heap buffers owned by a PID label. This models ownership, bounds checks and
//! exhaustion; it does not manage physical frames or page tables (that is Track B's job).

use crate::Pid;
use log::info;
use std::collections::HashMap;
use std::sync::RwLock;

pub const DEFAULT_TOTAL_BYTES: usize = 64 * 1024 * 1024;

struct MemoryBlock {
    data: Vec<u8>,
}

pub struct MemoryManager {
    blocks: RwLock<HashMap<Pid, MemoryBlock>>,
    total: usize,
}

impl Default for MemoryManager {
    fn default() -> Self {
        Self::with_capacity(DEFAULT_TOTAL_BYTES)
    }
}

impl MemoryManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(total: usize) -> Self {
        Self {
            blocks: RwLock::new(HashMap::new()),
            total,
        }
    }

    pub fn used(&self) -> usize {
        self.blocks
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .values()
            .map(|b| b.data.len())
            .sum()
    }

    pub fn total(&self) -> usize {
        self.total
    }

    /// Allocate a zeroed region of `size` bytes for `pid`; returns the size allocated.
    pub fn allocate_memory(&self, pid: Pid, size: usize) -> Result<usize, String> {
        if size == 0 {
            return Err("cannot allocate zero bytes".into());
        }
        let mut blocks = self.blocks.write().unwrap_or_else(|p| p.into_inner());
        if blocks.contains_key(&pid) {
            return Err(format!("memory already allocated for process {pid}"));
        }
        let used: usize = blocks.values().map(|b| b.data.len()).sum();
        match used.checked_add(size) {
            Some(n) if n <= self.total => {}
            _ => {
                return Err(format!(
                    "out of memory: {size} requested, {} free",
                    self.total - used
                ))
            }
        }
        blocks.insert(
            pid,
            MemoryBlock {
                data: vec![0; size],
            },
        );
        info!("allocated {size} bytes for process {pid}");
        Ok(size)
    }

    pub fn deallocate_memory(&self, pid: Pid) -> Result<(), String> {
        let mut blocks = self.blocks.write().unwrap_or_else(|p| p.into_inner());
        blocks
            .remove(&pid)
            .map(|_| ())
            .ok_or_else(|| format!("no memory allocated for process {pid}"))
    }

    pub fn read_memory(&self, pid: Pid, offset: usize, size: usize) -> Result<Vec<u8>, String> {
        let blocks = self.blocks.read().unwrap_or_else(|p| p.into_inner());
        let b = blocks
            .get(&pid)
            .ok_or_else(|| format!("no memory allocated for process {pid}"))?;
        let end = offset.checked_add(size).ok_or("read range overflows")?;
        b.data
            .get(offset..end)
            .map(|s| s.to_vec())
            .ok_or_else(|| "read exceeds allocated memory size".into())
    }

    pub fn write_memory(&self, pid: Pid, offset: usize, data: &[u8]) -> Result<(), String> {
        let mut blocks = self.blocks.write().unwrap_or_else(|p| p.into_inner());
        let b = blocks
            .get_mut(&pid)
            .ok_or_else(|| format!("no memory allocated for process {pid}"))?;
        let end = offset
            .checked_add(data.len())
            .ok_or("write range overflows")?;
        let dst = b
            .data
            .get_mut(offset..end)
            .ok_or("write exceeds allocated memory size")?;
        dst.copy_from_slice(data);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocate_write_read_free() {
        let m = MemoryManager::with_capacity(1024);
        assert_eq!(m.allocate_memory(1, 16), Ok(16));
        m.write_memory(1, 4, &[1, 2, 3]).unwrap();
        assert_eq!(m.read_memory(1, 3, 5).unwrap(), vec![0, 1, 2, 3, 0]);
        assert_eq!(m.used(), 16);
        m.deallocate_memory(1).unwrap();
        assert_eq!(m.used(), 0);
        assert!(m.deallocate_memory(1).is_err());
    }

    #[test]
    fn bounds_and_overflow_rejected() {
        let m = MemoryManager::with_capacity(1024);
        m.allocate_memory(1, 8).unwrap();
        assert!(m.read_memory(1, 4, 5).is_err());
        assert!(m.write_memory(1, 7, &[1, 2]).is_err());
        assert!(m.read_memory(1, usize::MAX, 2).is_err());
        assert!(m.write_memory(2, 0, &[1]).is_err());
    }

    #[test]
    fn quota_and_duplicates() {
        let m = MemoryManager::with_capacity(100);
        m.allocate_memory(1, 60).unwrap();
        assert!(m.allocate_memory(2, 41).is_err());
        assert!(m.allocate_memory(1, 1).is_err());
        assert!(m.allocate_memory(3, 0).is_err());
        assert!(m.allocate_memory(2, 40).is_ok());
    }
}
