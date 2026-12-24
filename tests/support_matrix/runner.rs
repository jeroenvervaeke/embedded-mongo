//! Runs a probe in a child process and reports whether it passed.

use crate::{
    probes::{Probe, Status},
    scratch,
};
use anyhow::{Context, Result, anyhow};
use std::{
    env, fs,
    fs::File,
    process::{Command, Stdio},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(120);

pub struct Outcome {
    pub status: Status,
    /// Last line the child printed to stderr. For the console only: it is not stable enough
    /// to put in the report.
    pub detail: String,
}

/// Runs the probes a few at a time, because the slowest one waits on a 60-second timer.
pub fn run_all(probes: &[Probe]) -> Result<Vec<Outcome>> {
    let next = AtomicUsize::new(0);
    let finished = Mutex::new(Vec::new());
    let workers = thread::available_parallelism().map_or(2, |n| n.get().min(4));
    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::SeqCst);
                    let Some(probe) = probes.get(index) else {
                        break;
                    };
                    let outcome = run_probe(index, probe);
                    finished
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push((index, outcome));
                }
            });
        }
    });
    let mut finished = finished
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner);
    finished.sort_by_key(|(index, _)| *index);
    finished.into_iter().map(|(_, outcome)| outcome).collect()
}

fn run_probe(index: usize, probe: &Probe) -> Result<Outcome> {
    let scratch = scratch::directory("matrix-");
    let log_path = scratch.path().join("stderr.log");

    let mut child = Command::new(env::current_exe()?)
        .args(["--probe", &index.to_string()])
        .env("EMBEDDED_MONGODB_PROBE_TMPDIR", scratch.path())
        .stdout(Stdio::null())
        .stderr(File::create(&log_path)?)
        .spawn()
        .context("spawning the probe process")?;

    let started = Instant::now();
    let exit = loop {
        if let Some(exit) = child.try_wait()? {
            break Some(exit);
        }
        if started.elapsed() > TIMEOUT {
            child.kill()?;
            child.wait()?;
            break None;
        }
        thread::sleep(Duration::from_millis(25));
    };

    let log = fs::read_to_string(&log_path).unwrap_or_default();
    let last = log.lines().last().unwrap_or_default();
    let (status, detail) = match exit {
        Some(exit) if exit.success() => (Status::Supported, String::new()),
        Some(exit) => (Status::Unsupported, format!("{exit}: {last}")),
        None => (Status::Unsupported, format!("timed out after {TIMEOUT:?}")),
    };
    if !detail.is_empty() {
        eprintln!("{:?} \"{}\" failed: {detail}", probe.engine, probe.feature);
    }
    eprintln!(
        "{:<8} {:<12} {:<70} {status:?}",
        format!("{:?}", probe.engine),
        probe.area,
        probe.feature
    );
    Ok(Outcome { status, detail })
}

pub fn run_child(probes: &[Probe], index: &str) -> Result<()> {
    let probe = index
        .parse::<usize>()
        .ok()
        .and_then(|index| probes.get(index))
        .ok_or_else(|| anyhow!("no probe numbered {index}"))?;
    let dir = scratch::directory("probe-");
    (probe.check)(dir.path())
}
