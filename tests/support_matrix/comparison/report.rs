use super::{Cell, Row};
use crate::{probes::Status, runner::Outcome};
use anyhow::{Context, Result};
use std::fmt::Write;

const INTRO: &str = "\
# Features compared with SQLite

`UPDATE_SUPPORT_REPORT=1 cargo test --test support_matrix` generates this file. Do not edit it by hand.

Yes and No are the results of probes that run against embedded-mongodb and against the SQLite
bundled with `rusqlite`. That build includes the JSON functions, FTS5 and R-Tree. The text after them names what
provides the feature, or what the probe tried. A dash means that the engine has no command or
syntax for a probe to try, so nothing was run.
";

const OUTRO: &str = "\
## Not compared

- Speed and database size. See [prototype-benchmarks.md](prototype-benchmarks.md).
- Language bindings, platforms, maturity, licensing and support.
- Crash recovery, large data sets and access from several processes.
- SQLite extensions that the bundled build leaves out.
";

pub fn render<'a>(rows: impl Iterator<Item = &'a Row>, outcomes: &[Outcome]) -> Result<String> {
    let mut outcomes = outcomes.iter();
    let mut cell = |cell: &Cell| -> Result<String> {
        let Cell::Probed { how, .. } = cell else {
            return Ok("—".to_owned());
        };
        let outcome = outcomes.next().context("a probed cell has no outcome")?;
        let answer = match outcome.status {
            Status::Supported => "Yes",
            Status::Unsupported => "No",
        };
        Ok(format!("{answer}: {how}"))
    };

    let mut out = String::from(INTRO);
    let mut area = "";
    for row in rows {
        if row.area != area {
            area = row.area;
            write!(
                out,
                "\n## {area}\n\n| Feature | embedded-mongodb | SQLite |\n| --- | --- | --- |\n"
            )?;
        }
        let mongodb = cell(&row.mongodb)?;
        let sqlite = cell(&row.sqlite)?;
        writeln!(out, "| {} | {mongodb} | {sqlite} |", row.feature)?;
    }
    write!(out, "\n{OUTRO}")?;
    Ok(out)
}
