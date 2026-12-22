//! Probes every feature the README talks about and checks the result against `docs/SUPPORT.md`.
//!
//! Each probe runs in its own process, because the engine is a process-global singleton and an
//! unsupported feature may abort the process rather than return an error. The run fails when:
//!
//! - a probe disagrees with its expectation in `probes.rs` (a feature was dropped, or one that
//!   was listed as unsupported now works), or
//! - the report rendered from the results differs from the committed `docs/SUPPORT.md`.
//!
//! `UPDATE_SUPPORT_REPORT=1 cargo test --test support_matrix` rewrites the report.

#[path = "../scratch/mod.rs"]
mod scratch;

mod probes;
mod report;
mod runner;

use anyhow::{Result, bail};
use probes::{PROBES, Status};
use std::{env, fs, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let result = match args.iter().position(|arg| arg == "--probe") {
        Some(at) => args
            .get(at + 1)
            .map_or_else(bail_usage, |index| runner::run_child(index)),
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

fn run_matrix() -> Result<()> {
    let outcomes = runner::run_all(PROBES)?;

    let mismatches = PROBES
        .iter()
        .zip(&outcomes)
        .filter(|(probe, outcome)| probe.expected != outcome.status)
        .map(|(probe, outcome)| match outcome.status {
            Status::Unsupported => format!(
                "DROPPED: \"{}\" is expected to work but does not.\n    {}",
                probe.feature, outcome.detail
            ),
            Status::Supported => format!(
                "NEWLY SUPPORTED: \"{}\" works now. Change its probe to `supported` and update the report.",
                probe.feature
            ),
        })
        .collect::<Vec<_>>();

    let rendered = report::render(PROBES, &outcomes);
    if let Ok(summary) = env::var("GITHUB_STEP_SUMMARY") {
        // Best effort: the manylinux container runs the tests as a user that cannot write it.
        if let Err(error) = fs::write(&summary, &rendered) {
            eprintln!("could not write the step summary to {summary}: {error}");
        }
    }
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/SUPPORT.md");
    if env::var_os("UPDATE_SUPPORT_REPORT").is_some() {
        fs::write(&path, &rendered)?;
    } else if fs::read_to_string(&path).ok().as_deref() != Some(rendered.as_str()) {
        bail!(
            "docs/SUPPORT.md is out of date. Run `UPDATE_SUPPORT_REPORT=1 cargo test --test support_matrix` and commit it.\n{}",
            mismatches.join("\n")
        );
    }

    if !mismatches.is_empty() {
        bail!("{}", mismatches.join("\n"));
    }
    println!("{} features probed, all as expected.", PROBES.len());
    Ok(())
}
