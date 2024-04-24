use std::sync::{Arc, Mutex, mpsc};
use std::collections::HashMap;
use log::{info, warn, error};

struct Message {
    sender_pid: u32,
    content: String,
}

pub struct IPCManager {
    channels: Mutex<HashMap<u32, mpsc::Sender<Message>>>,
    receivers: Mutex<HashMap<u32, mpsc::Receiver<Message>>>,
}

impl IPCManager {
    pub fn new() -> Arc<Self> {
        Arc::new(IPCManager {
            channels: Mutex::new(HashMap::new()),
            receivers: Mutex::new(HashMap::new()),
        })
    }

    pub fn create_channel(self: &Arc<Self>, pid: u32) {
        let (tx, rx) = mpsc::channel::<Message>();
        self.channels.lock().unwrap().insert(pid, tx);
        self.receivers.lock().unwrap().insert(pid, rx);
        info!("Channel created for process {}", pid);
    }

    pub fn send_message(self: &Arc<Self>, sender_pid: u32, recipient_pid: u32, message: String) -> Result<(), String> {
        let channels = self.channels.lock().unwrap();
        if let Some(channel) = channels.get(&recipient_pid) {
            let msg = Message { sender_pid, content: message };
            channel.send(msg).map_err(|e| e.to_string())
        } else {
            Err("Recipient process does not exist".to_string())
        }
    }

    pub fn broadcast_message(self: &Arc<Self>, sender_pid: u32, message: String) -> Result<usize, String> {
        let channels = self.channels.lock().unwrap();
        let mut count = 0;
        for (&pid, channel) in channels.iter() {
            if pid != sender_pid { // Avoid sending message to the sender itself
                let msg = Message { sender_pid, content: message.clone() };
                if let Ok(_) = channel.send(msg) {
                    count += 1;
                } else {
                    warn!("Failed to send message to process {}", pid);
                }
            }
        }
        info!("Broadcast message from process {} to {} recipients", sender_pid, count);
        Ok(count)
    }

    pub fn receive_message(self: &Arc<Self>, pid: u32) -> Option<Message> {
        let receivers = self.receivers.lock().unwrap();
        if let Some(receiver) = receivers.get(&pid) {
            receiver.try_recv().ok()
        } else {
            None
        }
    }
}
