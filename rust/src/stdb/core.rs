use super::types::DbEvent;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

pub struct DrainResult {
    pub events: Vec<DbEvent>,
    pub disconnected: bool,
}

pub struct EventRuntime {
    tx: Sender<DbEvent>,
    rx: Receiver<DbEvent>,
}

impl EventRuntime {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx }
    }

    pub fn sender(&self) -> Sender<DbEvent> {
        self.tx.clone()
    }

    pub fn drain(&mut self) -> DrainResult {
        let mut events = Vec::new();
        let mut disconnected = false;

        loop {
            match self.rx.try_recv() {
                Ok(event) => events.push(event),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }

        DrainResult {
            events,
            disconnected,
        }
    }
}
