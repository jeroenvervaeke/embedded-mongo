//! Probes every feature the README talks about and checks the result against `docs/SUPPORT.md`,
//! and probes the same capabilities on SQLite for `docs/SQLITE_COMPARISON.md`.
//!
//! Each probe runs in its own process, because the engine is a process-global singleton and an
//! unsupported feature may abort the process rather than return an error. The run fails when:
//!
//! - a probe disagrees with its expectation in `probes.rs` (a feature was dropped, or one that
//!   was listed as unsupported now works), or
//! - a report rendered from the results differs from the committed one.
//!
//! `UPDATE_SUPPORT_REPORT=1 cargo test --test support_matrix` rewrites the reports.

#[path = "../scratch/mod.rs"]
mod scratch;

mod comparison;
mod probes;
mod report;
mod runner;

use anyhow::{Context, Result, bail};
use probes::{PROBES, Probe, Status};
use std::{env, fs, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let result = match args.iter().position(|arg| arg == "--probe") {
        Some(at) => args
            .get(at + 1)
            .map_or_else(bail_usage, |index| runner::run_child(&all_probes(), index)),
        None => run_matrix(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

fn bail_usage() -> Result<()> {
    bail!("usage: --probe <index>")
}

/// The support matrix first, then the probed cells of the comparison. A child process finds its
/// probe by position in this list.
fn all_probes() -> Vec<Probe> {
    PROBES.iter().copied().chain(comparison::probes()).collect()
}

fn run_matrix() -> Result<()> {
    let probes = all_probes();
    let outcomes = runner::run_all(&probes)?;
    let (support, compared) = outcomes.split_at(PROBES.len());

    let mut failures = probes
        .iter()
        .zip(&outcomes)
        .filter(|(probe, outcome)| probe.expected != outcome.status)
        .map(|(probe, outcome)| match outcome.status {
            Status::Unsupported => format!(
                "DROPPED ({:?}): \"{}\" is expected to work but does not.\n    {}",
                probe.engine, probe.feature, outcome.detail
            ),
            Status::Supported => format!(
                "NEWLY SUPPORTED ({:?}): \"{}\" works now. Change its expectation and update the report.",
                probe.engine, probe.feature
            ),
        })
        .collect::<Vec<_>>();

    let support_report = report::render(PROBES, support);
    let comparison_report = comparison::render(compared)?;
    if let Ok(summary) = env::var("GITHUB_STEP_SUMMARY") {
        // Best effort: the manylinux container runs the tests as a user that cannot write it.
        let rendered = format!("{support_report}\n{comparison_report}");
        if let Err(error) = fs::write(&summary, rendered) {
            eprintln!("could not write the step summary to {summary}: {error}");
        }
    }
    failures.extend(publish("docs/SUPPORT.md", &support_report)?);
    failures.extend(publish("docs/SQLITE_COMPARISON.md", &comparison_report)?);

    if !failures.is_empty() {
        bail!("{}", failures.join("\n"));
    }
    println!("{} probes, all as expected.", probes.len());
    Ok(())
}

/// Writes the report when asked to. Otherwise returns why the committed one is not good enough.
fn publish(file: &str, rendered: &str) -> Result<Option<String>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
    if env::var_os("UPDATE_SUPPORT_REPORT").is_some() {
        fs::write(&path, rendered).with_context(|| format!("writing {file}"))?;
        return Ok(None);
    }
    let current = fs::read_to_string(&path).ok();
    Ok((current.as_deref() != Some(rendered)).then(|| {
        format!(
            "{file} is out of date. Run `UPDATE_SUPPORT_REPORT=1 cargo test --test support_matrix` and commit it."
        )
    }))
}
