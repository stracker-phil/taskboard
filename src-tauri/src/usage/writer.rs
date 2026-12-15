//! A thread that appends the queued lines to the month's file, so recording never waits on the disk.

use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use burrow_core::lock::MutexExt;

use super::files::file_name;

pub struct Writer {
    /// `None` once closed.
    worker: Mutex<Option<Worker>>,
}

/// The writing thread and the queue it reads.
struct Worker {
    queue: Sender<String>,
    thread: JoinHandle<()>,
}

impl Writer {
    pub fn start(dir: PathBuf) -> Self {
        let (send, receive) = channel();
        let thread = std::thread::Builder::new()
            .name("usage-log".into())
            .spawn(move || write_until_closed(&dir, &receive));
        let worker = match thread {
            Ok(thread) => Some(Worker {
                queue: send,
                thread,
            }),
            Err(e) => {
                log::warn!("The usage log doesn't record: {:?}", e.kind());
                None
            }
        };
        Self {
            worker: Mutex::new(worker),
        }
    }

    /// After `close`, or once the thread ended, the line is dropped like a failed write.
    pub fn send(&self, line: String) {
        if let Some(worker) = &*self.worker.lock_unpoisoned() {
            let _ = worker.queue.send(line);
        }
    }

    /// Ends the thread once it wrote what is queued.
    pub fn close(&self) {
        let worker = self.worker.lock_unpoisoned().take();
        if let Some(Worker { queue, thread }) = worker {
            drop(queue);
            let _ = thread.join();
        }
    }
}

/// Each wake-up writes everything queued by then in one append; a failed write drops those lines.
fn write_until_closed(dir: &Path, receive: &Receiver<String>) {
    while let Ok(first) = receive.recv() {
        let mut batch = first + "\n";
        for line in receive.try_iter() {
            batch.push_str(&line);
            batch.push('\n');
        }
        if let Err(e) = append(dir, &batch) {
            log::debug!("Usage lines were dropped: {:?}", e.kind());
        }
    }
}

fn append(dir: &Path, text: &str) -> std::io::Result<()> {
    burrow_core::fs::create_private_dir(dir)?;
    let path = dir.join(file_name(chrono::Local::now().date_naive()));
    OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)?
        .write_all(text.as_bytes())
}
