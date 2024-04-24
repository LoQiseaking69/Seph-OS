use std::collections::{HashMap, BinaryHeap};
use std::sync::{Arc, Mutex};
use log::{info, warn, error};

struct Process {
    pid: u32,
    priority: u32,
    state: ProcessState,
}

enum ProcessState {
    Runnable,
    Waiting,
    Terminated,
}

impl PartialEq for Process {
    fn eq(&self, other: &Self) -> bool {
        self.pid == other.pid
    }
}

impl Eq for Process {}

impl Ord for Process {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.priority.cmp(&self.priority)
    }
}

impl PartialOrd for Process {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

pub struct Scheduler {
    processes: Mutex<HashMap<u32, Process>>,
    queue: Mutex<BinaryHeap<Process>>,
}

impl Scheduler {
    pub fn new() -> Arc<Self> {
        Arc::new(Scheduler {
            processes: Mutex::new(HashMap::new()),
            queue: Mutex::new(BinaryHeap::new()),
        })
    }

    pub fn add_process(self: &Arc<Self>, pid: u32, priority: u32) {
        let process = Process {
            pid,
            priority,
            state: ProcessState::Runnable,
        };
        let mut processes = self.processes.lock().unwrap();
        processes.insert(pid, process.clone());
        let mut queue = self.queue.lock().unwrap();
        queue.push(process);
        info!("Process {} added with priority {}", pid, priority);
    }

    pub fn schedule(self: &Arc<Self>) -> Option<u32> {
        let mut queue = self.queue.lock().unwrap();
        let scheduled_process = queue.pop();
        scheduled_process.map(|process| {
            info!("Scheduling process {}", process.pid);
            process.pid
        })
    }

    pub fn change_priority(self: &Arc<Self>, pid: u32, new_priority: u32) -> Result<(), String> {
        let mut processes = self.processes.lock().unwrap();
        if let Some(process) = processes.get_mut(&pid) {
            process.priority = new_priority;
            let mut queue = self.queue.lock().unwrap();
            queue.push(process.clone());
            info!("Priority of process {} changed to {}", pid, new_priority);
            Ok(())
        } else {
            error!("Process {} not found", pid);
            Err("Process not found".to_string())
        }
    }

    pub fn terminate_process(self: &Arc<Self>, pid: u32) {
        let mut processes = self.processes.lock().unwrap();
        if let Some(process) = processes.get_mut(&pid) {
            process.state = ProcessState::Terminated;
            info!("Process {} terminated", pid);
        } else {
            warn!("Attempted to terminate non-existing process {}", pid);
        }
    }
}
