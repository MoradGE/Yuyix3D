//! One tracing setup for every binary.
//!
//! Filter with `VICTORY_LOG` (falls back to `RUST_LOG`), e.g.
//! `VICTORY_LOG=victory_loader=trace,info`. Debug and trace output exist
//! only in builds with the `diagnostics` feature; a plain release build
//! logs info and above whatever the filter asks for.
//!
//! `VICTORY_LOG_FILE=<path>`: every line is added to that file too, without
//! colours (`victory play` names one for each start).
//!
//! (Yuyix3D, from our victory-gta6 842693d) Lines go to standard error, and
//! to the file, from threads of their own (`VICTORY_LOG_SYNC=1`: written by
//! the thread that logs, as before). On Series S on an RTX 3060 Ti 8 GB
//! (2026-11-26) the render thread, which writes the frame statistics once a
//! second, waited 200 to 950 ms for each line: frames of 2 s and more were
//! 41 in a seven minute run with the info lines and 3 with warnings alone.
//! In victory-scarlett the same change took the 5-second stretches with a
//! frame over 1 s from 17 to 2. A thread that logs now only hands its line
//! over.

use std::io::Write;
use std::sync::mpsc::{Receiver, Sender, channel};

use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// The most verbose level this build can log.
const CAP: LevelFilter = if cfg!(feature = "diagnostics") {
    LevelFilter::TRACE
} else {
    LevelFilter::INFO
};

pub fn init(default_level: &str) {
    let filter = std::env::var("VICTORY_LOG")
        .or_else(|_| std::env::var("RUST_LOG"))
        .ok()
        .and_then(|v| EnvFilter::try_new(v).ok())
        .unwrap_or_else(|| EnvFilter::new(default_level));
    // (Opened again right after it was made: a virus scanner may hold a new
    // file for a moment, so a refusal is tried again a few times.)
    let open = |path: &std::ffi::OsString| {
        let mut tries = 0;
        loop {
            match std::fs::OpenOptions::new().create(true).append(true).open(path) {
                Ok(file) => return Some(file),
                Err(_) if tries < 20 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                Err(e) => {
                    eprintln!("VICTORY_LOG_FILE: no log file ({e}); this run logs to this window only");
                    return None;
                }
            }
        }
    };
    let file = std::env::var_os("VICTORY_LOG_FILE").filter(|path| !path.is_empty()).and_then(|path| open(&path));
    let sync = std::env::var_os("VICTORY_LOG_SYNC").is_some_and(|v| v == "1");
    let registry = tracing_subscriber::registry().with(CAP).with(filter);
    if sync {
        let file = file.map(|file| {
            tracing_subscriber::fmt::layer()
                .with_target(true)
                .with_ansi(false)
                .with_writer(std::sync::Mutex::new(file))
        });
        let _ = registry
            .with(tracing_subscriber::fmt::layer().with_target(true).with_writer(std::io::stderr))
            .with(file)
            .try_init();
        return;
    }
    // Each sink has its writing thread; a sink whose thread could not be made
    // is written by the thread that logs, as before.
    let err = writer_thread(std::io::stderr()).map(|(lines, _)| lines);
    let file_lines = file.and_then(|file| writer_thread(file).map(|(lines, _)| lines));
    let err_layer = match err {
        Some(lines) => tracing_subscriber::fmt::layer()
            .with_target(true)
            .with_writer(Either::Handed(lines))
            .boxed(),
        None => tracing_subscriber::fmt::layer().with_target(true).with_writer(std::io::stderr).boxed(),
    };
    let file_layer = file_lines.map(|lines| {
        tracing_subscriber::fmt::layer()
            .with_target(true)
            .with_ansi(false)
            .with_writer(Either::Handed(lines))
            .boxed()
    });
    let _ = registry.with(err_layer).with(file_layer).try_init();
}

use tracing_subscriber::Layer;

/// The writer a layer is given: lines handed to a writing thread.
#[derive(Clone)]
enum Either {
    Handed(Sender<Vec<u8>>),
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Either {
    type Writer = Handed;

    fn make_writer(&'a self) -> Self::Writer {
        match self {
            Either::Handed(lines) => Handed(lines.clone()),
        }
    }
}

/// What a thread that logs writes to: the bytes are handed to the writing
/// thread ([`writer_thread`]) as they are. The formatter writes an event's
/// line in one call, so lines of different threads do not mix.
struct Handed(Sender<Vec<u8>>);

impl Write for Handed {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        // A writing thread that is gone takes nothing: the line is lost,
        // the caller is not held up.
        let _ = self.0.send(bytes.to_vec());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A thread that writes what is handed to it to `out`, in the order it is
/// handed, and flushes whenever nothing more is waiting (so that a crash
/// loses no more than the lines of its last moment). Its sender, and the
/// thread, which ends when every sender is dropped.
fn writer_thread<W: Write + Send + 'static>(out: W) -> Option<(Sender<Vec<u8>>, std::thread::JoinHandle<()>)> {
    let (lines, handed) = channel::<Vec<u8>>();
    let thread = std::thread::Builder::new()
        .name("victory-log".into())
        .spawn(move || write_all_handed(out, &handed))
        .ok()?;
    Some((lines, thread))
}

fn write_all_handed<W: Write>(out: W, handed: &Receiver<Vec<u8>>) {
    let mut out = std::io::BufWriter::with_capacity(1 << 16, out);
    while let Ok(line) = handed.recv() {
        let _ = out.write_all(&line);
        while let Ok(more) = handed.try_recv() {
            let _ = out.write_all(&more);
        }
        let _ = out.flush();
    }
    let _ = out.flush();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// A writer whose bytes the test can read.
    #[derive(Clone, Default)]
    struct Shared(Arc<Mutex<Vec<u8>>>);

    impl Write for Shared {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn handed_lines_are_written_whole_and_in_order() {
        let out = Shared::default();
        let (lines, thread) = writer_thread(out.clone()).unwrap();
        let mut writers: Vec<Handed> = (0..3).map(|_| Handed(lines.clone())).collect();
        for i in 0..300 {
            let line = format!("line {i}\n");
            writers[i % 3].write_all(line.as_bytes()).unwrap();
        }
        drop(writers);
        drop(lines);
        thread.join().unwrap();
        let text = String::from_utf8(out.0.lock().unwrap().clone()).unwrap();
        let expected: String = (0..300).map(|i| format!("line {i}\n")).collect();
        assert_eq!(text, expected);
    }

    #[test]
    fn a_line_handed_to_a_gone_thread_does_not_fail_the_caller() {
        let (lines, handed) = channel::<Vec<u8>>();
        drop(handed);
        let mut writer = Handed(lines);
        assert_eq!(writer.write(b"lost\n").unwrap(), 5);
    }
}
