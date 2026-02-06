// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Terminal spinner for showing task progress

#![allow(dead_code)] // API methods available for future use

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Animated spinner for CLI feedback
pub struct Spinner {
    message: String,
    running: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Spinner {
    /// Spinner animation frames
    const FRAMES: &'static [&'static str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

    /// Create and start a new spinner with the given message
    pub fn start(message: impl Into<String>) -> Self {
        let message = message.into();
        let running = Arc::new(AtomicBool::new(true));
        let running_clone = Arc::clone(&running);
        let msg_clone = message.clone();

        let handle = thread::spawn(move || {
            let mut frame_idx = 0;
            let stdout = io::stdout();

            while running_clone.load(Ordering::Relaxed) {
                let frame = Self::FRAMES[frame_idx % Self::FRAMES.len()];
                
                // Print spinner frame with message
                {
                    let mut handle = stdout.lock();
                    let _ = write!(handle, "\r\x1b[36m{}\x1b[0m {}", frame, msg_clone);
                    let _ = handle.flush();
                }

                frame_idx += 1;
                thread::sleep(Duration::from_millis(80));
            }

            // Clear the spinner line
            {
                let mut handle = stdout.lock();
                let _ = write!(handle, "\r\x1b[K");
                let _ = handle.flush();
            }
        });

        Self {
            message,
            running,
            handle: Some(handle),
        }
    }

    /// Update the spinner message
    pub fn set_message(&mut self, message: impl Into<String>) {
        self.message = message.into();
    }

    /// Stop the spinner with a success message
    pub fn success(self, message: impl AsRef<str>) {
        self.stop();
        println!("\x1b[32m✓\x1b[0m {}", message.as_ref());
    }

    /// Stop the spinner with a failure message
    pub fn fail(self, message: impl AsRef<str>) {
        self.stop();
        println!("\x1b[31m✗\x1b[0m {}", message.as_ref());
    }

    /// Stop the spinner with an info message
    pub fn info(self, message: impl AsRef<str>) {
        self.stop();
        println!("\x1b[36mℹ\x1b[0m {}", message.as_ref());
    }

    /// Stop the spinner without printing anything
    pub fn stop(mut self) {
        self.stop_internal();
    }

    fn stop_internal(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for Spinner {
    fn drop(&mut self) {
        self.stop_internal();
    }
}