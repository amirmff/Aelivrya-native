//! In-memory log ring the UI renders; the file writer comes with the logging pass.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone)]
pub struct Log {
    lines: Arc<Mutex<VecDeque<String>>>,
    started: Instant,
    capacity: usize,
}

impl Log {
    pub fn new(capacity: usize) -> Self {
        Self {
            lines: Arc::new(Mutex::new(VecDeque::with_capacity(capacity))),
            started: Instant::now(),
            capacity,
        }
    }

    pub fn push(&self, level: &str, message: impl Into<String>) {
        let stamp = self.started.elapsed().as_secs();
        let line = format!(
            "[{:02}:{:02}] {:<5} {}",
            stamp / 60,
            stamp % 60,
            level,
            message.into()
        );
        if let Ok(mut lines) = self.lines.lock() {
            if lines.len() == self.capacity {
                lines.pop_front();
            }
            lines.push_back(line);
        }
    }

    pub fn info(&self, message: impl Into<String>) {
        self.push("INFO", message);
    }

    pub fn warn(&self, message: impl Into<String>) {
        self.push("WARN", message);
    }

    pub fn error(&self, message: impl Into<String>) {
        self.push("ERROR", message);
    }

    pub fn debug(&self, message: impl Into<String>) {
        self.push("DEBUG", message);
    }

    pub fn snapshot(&self) -> Vec<String> {
        self.lines
            .lock()
            .map(|lines| lines.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn last(&self) -> Option<String> {
        self.lines.lock().ok().and_then(|lines| lines.back().cloned())
    }
}
