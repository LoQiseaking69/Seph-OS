//! Bounded message-passing reference backend.
//!
//! Each registered endpoint owns a bounded queue. Senders must themselves be registered, the
//! payload size is capped and a full queue is reported instead of growing without limit. The
//! PID is still a label, not an authenticated identity; on Track A the broker authenticates
//! callers with SO_PEERCRED-style credentials before mapping them to endpoints.

use crate::Pid;
use log::{info, warn};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

pub const DEFAULT_QUEUE_CAPACITY: usize = 64;
pub const DEFAULT_MAX_MESSAGE_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub sender_pid: Pid,
    pub recipient_pid: Pid,
    pub content: String,
}

impl Message {
    pub fn new(sender_pid: Pid, recipient_pid: Pid, content: String) -> Self {
        Self {
            sender_pid,
            recipient_pid,
            content,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum IpcError {
    UnknownSender(Pid),
    UnknownRecipient(Pid),
    TooLarge { size: usize, max: usize },
    QueueFull(Pid),
    AlreadyRegistered(Pid),
}

impl std::fmt::Display for IpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IpcError::UnknownSender(p) => write!(f, "sender {p} has no channel"),
            IpcError::UnknownRecipient(p) => write!(f, "recipient {p} does not exist"),
            IpcError::TooLarge { size, max } => write!(f, "message of {size} bytes exceeds {max}"),
            IpcError::QueueFull(p) => write!(f, "queue of {p} is full"),
            IpcError::AlreadyRegistered(p) => write!(f, "channel for {p} already exists"),
        }
    }
}

impl std::error::Error for IpcError {}

pub struct IPCManager {
    queues: Mutex<HashMap<Pid, VecDeque<Message>>>,
    capacity: usize,
    max_bytes: usize,
}

impl Default for IPCManager {
    fn default() -> Self {
        Self::with_limits(DEFAULT_QUEUE_CAPACITY, DEFAULT_MAX_MESSAGE_BYTES)
    }
}

impl IPCManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_limits(capacity: usize, max_bytes: usize) -> Self {
        Self {
            queues: Mutex::new(HashMap::new()),
            capacity: capacity.max(1),
            max_bytes,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<Pid, VecDeque<Message>>> {
        self.queues.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn create_channel(&self, pid: Pid) -> Result<(), IpcError> {
        let mut q = self.lock();
        if q.contains_key(&pid) {
            return Err(IpcError::AlreadyRegistered(pid));
        }
        q.insert(pid, VecDeque::new());
        info!("channel created for process {pid}");
        Ok(())
    }

    pub fn close_channel(&self, pid: Pid) -> usize {
        self.lock().remove(&pid).map(|q| q.len()).unwrap_or(0)
    }

    pub fn send_message(&self, msg: Message) -> Result<(), IpcError> {
        if msg.content.len() > self.max_bytes {
            return Err(IpcError::TooLarge {
                size: msg.content.len(),
                max: self.max_bytes,
            });
        }
        let mut q = self.lock();
        if !q.contains_key(&msg.sender_pid) {
            return Err(IpcError::UnknownSender(msg.sender_pid));
        }
        let cap = self.capacity;
        let to = msg.recipient_pid;
        let queue = q.get_mut(&to).ok_or(IpcError::UnknownRecipient(to))?;
        if queue.len() >= cap {
            return Err(IpcError::QueueFull(to));
        }
        queue.push_back(msg);
        Ok(())
    }

    /// Deliver `content` to every other endpoint; returns how many accepted it.
    pub fn broadcast_message(&self, sender_pid: Pid, content: &str) -> Result<usize, IpcError> {
        if content.len() > self.max_bytes {
            return Err(IpcError::TooLarge {
                size: content.len(),
                max: self.max_bytes,
            });
        }
        let mut q = self.lock();
        if !q.contains_key(&sender_pid) {
            return Err(IpcError::UnknownSender(sender_pid));
        }
        let cap = self.capacity;
        let mut count = 0;
        for (&pid, queue) in q.iter_mut() {
            if pid == sender_pid {
                continue;
            }
            if queue.len() >= cap {
                warn!("broadcast from {sender_pid}: queue of {pid} is full");
                continue;
            }
            queue.push_back(Message::new(sender_pid, pid, content.to_string()));
            count += 1;
        }
        Ok(count)
    }

    pub fn receive_message(&self, pid: Pid) -> Option<Message> {
        self.lock().get_mut(&pid).and_then(|q| q.pop_front())
    }

    pub fn pending(&self, pid: Pid) -> usize {
        self.lock().get(&pid).map(|q| q.len()).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn send_and_receive_in_order() {
        let ipc = IPCManager::new();
        ipc.create_channel(1).unwrap();
        ipc.create_channel(2).unwrap();
        ipc.send_message(Message::new(1, 2, "a".into())).unwrap();
        ipc.send_message(Message::new(1, 2, "b".into())).unwrap();
        assert_eq!(ipc.receive_message(2).unwrap().content, "a");
        assert_eq!(ipc.receive_message(2).unwrap().content, "b");
        assert!(ipc.receive_message(2).is_none());
    }

    #[test]
    fn unregistered_sender_and_recipient_rejected() {
        let ipc = IPCManager::new();
        ipc.create_channel(2).unwrap();
        assert_eq!(
            ipc.send_message(Message::new(9, 2, "x".into())),
            Err(IpcError::UnknownSender(9))
        );
        ipc.create_channel(1).unwrap();
        assert_eq!(
            ipc.send_message(Message::new(1, 7, "x".into())),
            Err(IpcError::UnknownRecipient(7))
        );
        assert_eq!(ipc.create_channel(1), Err(IpcError::AlreadyRegistered(1)));
    }

    #[test]
    fn bounds_are_enforced() {
        let ipc = IPCManager::with_limits(2, 4);
        ipc.create_channel(1).unwrap();
        ipc.create_channel(2).unwrap();
        assert!(matches!(
            ipc.send_message(Message::new(1, 2, "12345".into())),
            Err(IpcError::TooLarge { .. })
        ));
        ipc.send_message(Message::new(1, 2, "a".into())).unwrap();
        ipc.send_message(Message::new(1, 2, "b".into())).unwrap();
        assert_eq!(
            ipc.send_message(Message::new(1, 2, "c".into())),
            Err(IpcError::QueueFull(2))
        );
    }

    #[test]
    fn broadcast_skips_sender_and_full_queues() {
        let ipc = IPCManager::with_limits(1, 64);
        for p in 1..=3 {
            ipc.create_channel(p).unwrap();
        }
        ipc.send_message(Message::new(1, 3, "fill".into())).unwrap();
        assert_eq!(ipc.broadcast_message(1, "hi").unwrap(), 1);
        assert_eq!(ipc.pending(1), 0);
        assert_eq!(ipc.receive_message(2).unwrap().content, "hi");
    }
}
