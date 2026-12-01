use colored::Colorize;
use std::io::{self, IsTerminal, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;

const FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

pub struct Spinner {
    running: Arc<AtomicBool>,
    progress_chars: Arc<AtomicUsize>,
    handle: Option<JoinHandle<()>>,
    enabled: bool,
}

impl Spinner {
    pub fn start(message: impl Into<String>) -> Self {
        let running = Arc::new(AtomicBool::new(true));
        let progress_chars = Arc::new(AtomicUsize::new(0));
        let enabled = io::stderr().is_terminal();

        if !enabled {
            return Self {
                running,
                progress_chars,
                handle: None,
                enabled: false,
            };
        }

        let msg = message.into();
        let run_flag = Arc::clone(&running);
        let prog = Arc::clone(&progress_chars);

        let handle = tokio::spawn(async move {
            let start = Instant::now();
            let mut idx = 0usize;
            let mut ticker = tokio::time::interval(Duration::from_millis(85));
            while run_flag.load(Ordering::Relaxed) {
                ticker.tick().await;
                if !run_flag.load(Ordering::Relaxed) {
                    break;
                }
                let frame = FRAMES[idx % FRAMES.len()];
                idx = idx.wrapping_add(1);
                let elapsed = start.elapsed().as_secs_f32();
                let chars = prog.load(Ordering::Relaxed);
                let status = if chars > 0 {
                    format!("{} {} ({:.1}s, {} chars)", frame, msg, elapsed, chars)
                } else {
                    format!("{} {} ({:.1}s)", frame, msg, elapsed)
                };
                eprint!("\r\x1b[2K{}", status.cyan().dimmed());
                let _ = io::stderr().flush();
            }
            eprint!("\r\x1b[2K");
            let _ = io::stderr().flush();
        });

        Self {
            running,
            progress_chars,
            handle: Some(handle),
            enabled: true,
        }
    }

    pub fn progress_counter(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.progress_chars)
    }

    pub async fn stop(mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.await;
        }
        if self.enabled {
            eprint!("\r\x1b[2K");
            let _ = io::stderr().flush();
        }
    }
}

impl Drop for Spinner {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}
