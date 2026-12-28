#![forbid(unsafe_code)]
#![warn(missing_docs)]
//! The dedicated server binary (T040b): the OS adapter over the
//! `crpg_server` library, which owns the authoritative host and T154's run
//! loop. It reads one JSON configuration file, loads a host save, binds the
//! area's navigation mesh, starts the resumable QUIC adapter, and hosts the
//! loop on the runner thread. It writes one log line for every rejected client
//! message (through the library's intake observer, T040a) to standard error
//! and to an optional log file, and on the console command `quit`, Ctrl-C or a
//! stop signal it stops the loop, closes the adapter and saves the world back
//! to its save file.
//!
//! The binary reads no clock: the loop starts at `START_MS` (Reading 2). It
//! creates no thread: the main thread reads the console, the runner thread is
//! T154's and the signal handler's is the `ctrlc` crate's (Reading 13). The
//! exact contract is `tasks/T040.md`.

use std::ffi::OsString;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crpg_server::run::QuicHosting;
use crpg_server::runner::RunnerHandle;
use crpg_server::save::{save_host_file, SaveIdentity};
use crpg_server::serve::{serve, Log, Started};

/// The two usage lines `--help` prints (each ends with a newline).
const USAGE: &str =
    "Usage: crpg-server --config <path> [--unbound-pages]\n       crpg-server --help | --version\n";

/// What the command line asks for.
enum Command {
    /// Print the usage and exit 0.
    Help,
    /// Print the version and exit 0.
    Version,
    /// Serve with the configuration file at this path.
    Run {
        /// The configuration file's path.
        config: PathBuf,
        /// Start from a save with quest progress, though no pages run (T176).
        unbound_pages: bool,
    },
}

/// Reads the arguments after the program name. `--help` wins over
/// `--version`, which wins over a run. Otherwise arguments are read left to
/// right: `--config` takes its value, `--unbound-pages` sets the flag, and a
/// second `--config` or `--unbound-pages`, or anything else, is unknown; the
/// `Err` is the text after `crpg-server: usage: ` (B-10, T176 B-2).
fn parse_args(args: Vec<OsString>) -> Result<Command, String> {
    if args.iter().any(|a| a == "--help") {
        return Ok(Command::Help);
    }
    if args.iter().any(|a| a == "--version") {
        return Ok(Command::Version);
    }
    let unknown = |a: &OsString| format!("unknown argument {}", a.to_string_lossy());
    let mut config: Option<PathBuf> = None;
    let mut unbound_pages = false;
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.to_str() {
            Some("--config") => {
                if config.is_some() {
                    return Err(unknown(&arg));
                }
                match iter.next() {
                    Some(value) => config = Some(PathBuf::from(value)),
                    None => return Err("--config needs a value".to_owned()),
                }
            }
            Some("--unbound-pages") => {
                if unbound_pages {
                    return Err(unknown(&arg));
                }
                unbound_pages = true;
            }
            _ => return Err(unknown(&arg)),
        }
    }
    match config {
        Some(config) => Ok(Command::Run {
            config,
            unbound_pages,
        }),
        None => Err("missing --config".to_owned()),
    }
}

/// Locks `mutex`; a poisoned lock is used as is.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

// ---------------------------------------------------------------------------
// Stopping (Readings 13 and 14).
// ---------------------------------------------------------------------------

/// Set by the signal handler; polled by the end-of-input wait (B-17).
static STOP: AtomicBool = AtomicBool::new(false);

/// What a stop needs; taken exactly once, by `finish` or `die`.
struct Running {
    /// The loop's owner.
    handle: RunnerHandle<QuicHosting>,
    /// Where the world is saved.
    save: PathBuf,
    /// The campaign identity the save carries.
    identity: SaveIdentity,
    /// Where lines go.
    log: Log,
}

/// The slot `finish` and `die` take the [`Running`] from.
type Shared = Arc<Mutex<Option<Running>>>;

/// Why the server stops.
#[derive(Clone, Copy)]
enum Reason {
    /// The console command `quit`.
    Quit,
    /// Ctrl-C or a stop signal.
    Signal,
}

impl Reason {
    /// The word the stop line carries.
    fn word(self) -> &'static str {
        match self {
            Reason::Quit => "quit",
            Reason::Signal => "signal",
        }
    }
}

/// B-16: the one stop routine. Locks `shared`, stops the loop, closes the
/// adapter, saves, and exits **while still holding the lock**, so whichever
/// of the console and a signal gets the lock first finishes and the other
/// blocks until the process ends. Never release the guard before the exit.
fn finish(shared: &Shared, reason: Reason) -> ! {
    let mut guard = lock(shared);
    let Some(running) = guard.take() else {
        std::process::exit(1);
    };
    let Running {
        handle,
        save,
        identity,
        log,
    } = running;
    let exit = match handle.join() {
        Ok(exit) => exit,
        Err(_) => {
            log.line("crpg-server: error loop: panicked");
            std::process::exit(1);
        }
    };
    if let Some(error) = exit.error {
        log.line(&format!("crpg-server: error loop: {error}"));
        std::process::exit(1);
    }
    let shutdown = exit.host_loop.into_hosting().into_quic().shutdown(false);
    match save_host_file(&save, &shutdown.host, &identity) {
        Ok(()) => {
            log.line(&format!(
                "crpg-server: stop reason={} saved={}",
                reason.word(),
                save.display()
            ));
            std::process::exit(0);
        }
        Err(error) => {
            log.line(&format!("crpg-server: error save: {error}"));
            std::process::exit(1);
        }
    }
}

/// B-17's loop-death exit, under the held guard: no save is attempted.
fn die(mut slot: MutexGuard<'_, Option<Running>>) -> ! {
    let Some(running) = slot.take() else {
        std::process::exit(1);
    };
    let log = running.log.clone();
    let line = match running.handle.join() {
        Ok(exit) => match exit.error {
            Some(error) => format!("crpg-server: error loop: {error}"),
            None => "crpg-server: error loop: ended".to_owned(),
        },
        Err(_) => "crpg-server: error loop: panicked".to_owned(),
    };
    log.line(&line);
    std::process::exit(1);
}

/// B-15 and B-17: reads the console until `quit`, and after the end of input
/// keeps serving until a signal or the loop's death. Never returns.
fn console(shared: &Shared, log: &Log) -> ! {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match input.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        {
            let guard = lock(shared);
            match guard.as_ref() {
                Some(running) if running.handle.is_finished() => die(guard),
                Some(_) => {}
                None => std::process::exit(1),
            }
        }
        let text = String::from_utf8_lossy(&buf);
        let command = text.trim_matches(|c: char| c.is_ascii_whitespace());
        if command == "quit" {
            finish(shared, Reason::Quit);
        } else if !command.is_empty() {
            log.line(&format!("crpg-server: console: unknown command {command}"));
        }
    }
    // End of input: keep serving; a signal or the loop's death ends this.
    loop {
        if STOP.load(Ordering::SeqCst) {
            finish(shared, Reason::Signal);
        }
        let guard = lock(shared);
        match guard.as_ref() {
            Some(running) => {
                if running.handle.call(|_| ()).is_err() {
                    die(guard);
                }
            }
            None => std::process::exit(1),
        }
    }
}

fn main() {
    let command = match parse_args(std::env::args_os().skip(1).collect()) {
        Ok(command) => command,
        Err(text) => {
            eprintln!("crpg-server: usage: {text}");
            std::process::exit(2);
        }
    };
    match command {
        Command::Help => {
            let _ = io::stdout().write_all(USAGE.as_bytes());
        }
        Command::Version => {
            let line = format!(
                "crpg-server {}
",
                env!("CARGO_PKG_VERSION")
            );
            let _ = io::stdout().write_all(line.as_bytes());
        }
        Command::Run {
            config,
            unbound_pages,
        } => {
            let log = Log::new();
            match serve(&config, unbound_pages, &log) {
                Ok(started) => {
                    let Started {
                        handle,
                        save,
                        identity,
                        start_line,
                    } = started;
                    let shared: Shared = Arc::new(Mutex::new(Some(Running {
                        handle,
                        save,
                        identity,
                        log: log.clone(),
                    })));
                    let for_handler = Arc::clone(&shared);
                    if let Err(error) = ctrlc::set_handler(move || {
                        STOP.store(true, Ordering::SeqCst);
                        finish(&for_handler, Reason::Signal)
                    }) {
                        log.line(&format!("crpg-server: error signals: {error}"));
                        if let Some(running) = lock(&shared).take() {
                            let _ = running.handle.join();
                        }
                        std::process::exit(1);
                    }
                    log.line(&start_line);
                    console(&shared, &log);
                }
                Err(failure) => {
                    log.line(&format!(
                        "crpg-server: error {}: {}",
                        failure.stage, failure.detail
                    ));
                    std::process::exit(1);
                }
            }
        }
    }
}
