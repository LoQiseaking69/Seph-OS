use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use log::{info, warn, error};

struct MemoryBlock {
    pid: u32,
    size: usize,
    usage: usize,
    data: Vec<u8>,
}

pub struct MemoryManager {
    blocks: RwLock<HashMap<u32, MemoryBlock>>,
}

impl MemoryManager {
    pub fn new() -> Arc<Self> {
        Arc::new(MemoryManager {
            blocks: RwLock::new(HashMap::new()),
        })
    }

    pub fn allocate_memory(self: &Arc<Self>, pid: u32, size: usize) -> Result<(), String> {
        let mut blocks = self.blocks.write().unwrap();
        if blocks.contains_key(&pid) {
            return Err("Memory already allocated for this process".to_string());
        }

        let block = MemoryBlock {
            pid,
            size,
            usage: 0,
            data: vec![0; size],
        };

        blocks.insert(pid, block);
        info!("Allocated {} bytes for process {}", size, pid);
        Ok(())
    }

    pub fn deallocate_memory(self: &Arc<Self>, pid: u32) -> Result<(), String> {
        let mut blocks = self.blocks.write().unwrap();
        if blocks.remove(&pid).is_some() {
            info!("Memory deallocated for process {}", pid);
            Ok(())
        } else {
            Err("No memory allocated for this process".to_string())
        }
    }

    pub fn read_memory(self: &Arc<Self>, pid: u32, offset: usize, size: usize) -> Result<Vec<u8>, String> {
        let blocks = self.blocks.read().unwrap();
        if let Some(block) = blocks.get(&pid) {
            if offset + size > block.size {
                return Err("Read exceeds allocated memory size".to_string());
            }
            info!("Reading {} bytes from process {} at offset {}", size, pid, offset);
            Ok(block.data[offset..offset + size].to_vec())
        } else {
            Err("No memory allocated for this process".to_string())
        }
    }

    pub fn write_memory(self: &Arc<Self>, pid: u32, offset: usize, data: &[u8]) -> Result<(), String> {
        let mut blocks = self.blocks.write().unwrap();
        if let Some(block) = blocks.get_mut(&pid) {
            if offset + data.len() > block.size {
                return Err("Write exceeds allocated memory size".to_string());
            }
            for (i, &value) in data.iter().enumerate() {
                block.data[offset + i] = value;
            }
            info!("Written data to process {} at offset {}", pid, offset);
            Ok(())
        } else {
            Err("No memory allocated for this process".to_string())
        }
    }
}
