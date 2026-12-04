//! Priority scheduler reference backend.
//!
//! Higher `priority` values run first; equal priorities run in FIFO order of admission.
//! Changing a priority re-queues the process; stale heap entries are discarded lazily through a
//! per-process generation counter, so a process is never scheduled twice for one admission.

use crate::Pid;
use log::{info, warn};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessState {
    Runnable,
    Running,
    Waiting,
    Terminated,
}

#[derive(Clone, Debug)]
pub struct Process {
    pub pid: Pid,
    pub priority: u32,
    pub state: ProcessState,
    generation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct QueueEntry {
    pid: Pid,
    priority: u32,
    seq: u64,
    generation: u64,
}

impl Ord for QueueEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        // max-heap: larger priority first, then the earlier admission (smaller seq)
        self.priority
            .cmp(&other.priority)
            .then_with(|| other.seq.cmp(&self.seq))
    }
}

impl PartialOrd for QueueEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Default)]
struct Inner {
    processes: HashMap<Pid, Process>,
    queue: BinaryHeap<QueueEntry>,
    seq: u64,
}

#[derive(Default)]
pub struct Scheduler {
    inner: Mutex<Inner>,
}

impl Scheduler {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        // a poisoned lock only means another thread panicked mid-update; the data is still
        // structurally valid, so recover instead of propagating the panic
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Admit a new runnable process. Fails if the PID is already known and not terminated.
    pub fn add_process(&self, pid: Pid, priority: u32) -> Result<(), String> {
        let mut g = self.lock();
        if let Some(p) = g.processes.get(&pid) {
            if p.state != ProcessState::Terminated {
                return Err(format!("process {pid} already exists"));
            }
        }
        g.seq += 1;
        let seq = g.seq;
        g.processes.insert(
            pid,
            Process {
                pid,
                priority,
                state: ProcessState::Runnable,
                generation: 0,
            },
        );
        g.queue.push(QueueEntry {
            pid,
            priority,
            seq,
            generation: 0,
        });
        info!("process {pid} added with priority {priority}");
        Ok(())
    }

    /// Pick the next runnable process and mark it running.
    pub fn schedule(&self) -> Option<Pid> {
        let mut g = self.lock();
        while let Some(e) = g.queue.pop() {
            let Some(p) = g.processes.get_mut(&e.pid) else {
                continue;
            };
            if p.generation != e.generation || p.state != ProcessState::Runnable {
                continue; // stale entry (priority changed, or no longer runnable)
            }
            p.state = ProcessState::Running;
            info!("scheduling process {}", e.pid);
            return Some(e.pid);
        }
        None
    }

    /// Return a running or waiting process to the run queue.
    pub fn make_runnable(&self, pid: Pid) -> Result<(), String> {
        let mut g = self.lock();
        g.seq += 1;
        let seq = g.seq;
        let p = g
            .processes
            .get_mut(&pid)
            .ok_or_else(|| format!("process {pid} not found"))?;
        match p.state {
            ProcessState::Terminated => return Err(format!("process {pid} is terminated")),
            ProcessState::Runnable => return Ok(()),
            _ => {}
        }
        p.state = ProcessState::Runnable;
        p.generation += 1;
        let e = QueueEntry {
            pid,
            priority: p.priority,
            seq,
            generation: p.generation,
        };
        g.queue.push(e);
        Ok(())
    }

    /// Block a process; it is not scheduled until `make_runnable`.
    pub fn block(&self, pid: Pid) -> Result<(), String> {
        let mut g = self.lock();
        let p = g
            .processes
            .get_mut(&pid)
            .ok_or_else(|| format!("process {pid} not found"))?;
        if p.state == ProcessState::Terminated {
            return Err(format!("process {pid} is terminated"));
        }
        p.state = ProcessState::Waiting;
        p.generation += 1;
        Ok(())
    }

    pub fn change_priority(&self, pid: Pid, new_priority: u32) -> Result<(), String> {
        let mut g = self.lock();
        g.seq += 1;
        let seq = g.seq;
        let p = g
            .processes
            .get_mut(&pid)
            .ok_or_else(|| format!("process {pid} not found"))?;
        if p.state == ProcessState::Terminated {
            return Err(format!("process {pid} is terminated"));
        }
        p.priority = new_priority;
        p.generation += 1;
        let runnable = p.state == ProcessState::Runnable;
        let generation = p.generation;
        if runnable {
            g.queue.push(QueueEntry {
                pid,
                priority: new_priority,
                seq,
                generation,
            });
        }
        info!("priority of process {pid} changed to {new_priority}");
        Ok(())
    }

    pub fn terminate_process(&self, pid: Pid) -> Result<(), String> {
        let mut g = self.lock();
        match g.processes.get_mut(&pid) {
            Some(p) => {
                p.state = ProcessState::Terminated;
                p.generation += 1;
                info!("process {pid} terminated");
                Ok(())
            }
            None => {
                warn!("attempted to terminate non-existing process {pid}");
                Err(format!("process {pid} not found"))
            }
        }
    }

    pub fn state(&self, pid: Pid) -> Option<ProcessState> {
        self.lock().processes.get(&pid).map(|p| p.state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highest_priority_first_then_fifo() {
        let s = Scheduler::new();
        s.add_process(1, 1).unwrap();
        s.add_process(2, 5).unwrap();
        s.add_process(3, 5).unwrap();
        s.add_process(4, 3).unwrap();
        assert_eq!(s.schedule(), Some(2));
        assert_eq!(s.schedule(), Some(3));
        assert_eq!(s.schedule(), Some(4));
        assert_eq!(s.schedule(), Some(1));
        assert_eq!(s.schedule(), None);
    }

    #[test]
    fn priority_change_does_not_double_schedule() {
        let s = Scheduler::new();
        s.add_process(1, 1).unwrap();
        s.add_process(2, 2).unwrap();
        s.change_priority(1, 10).unwrap();
        assert_eq!(s.schedule(), Some(1));
        assert_eq!(s.schedule(), Some(2));
        assert_eq!(
            s.schedule(),
            None,
            "stale entry for pid 1 must be discarded"
        );
    }

    #[test]
    fn terminated_and_blocked_are_skipped() {
        let s = Scheduler::new();
        s.add_process(1, 9).unwrap();
        s.add_process(2, 8).unwrap();
        s.add_process(3, 7).unwrap();
        s.terminate_process(1).unwrap();
        s.block(2).unwrap();
        assert_eq!(s.schedule(), Some(3));
        assert_eq!(s.schedule(), None);
        s.make_runnable(2).unwrap();
        assert_eq!(s.schedule(), Some(2));
        assert_eq!(s.state(2), Some(ProcessState::Running));
    }

    #[test]
    fn duplicate_and_unknown_pids_are_errors() {
        let s = Scheduler::new();
        s.add_process(1, 1).unwrap();
        assert!(s.add_process(1, 2).is_err());
        assert!(s.change_priority(42, 1).is_err());
        assert!(s.terminate_process(42).is_err());
        s.terminate_process(1).unwrap();
        assert!(
            s.add_process(1, 2).is_ok(),
            "a terminated pid may be reused"
        );
    }
}
