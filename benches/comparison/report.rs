use crate::measure::Stats;
use std::time::Duration;

const BAR_WIDTH: usize = 24;

/// One benchmark, measured on every engine.
pub struct Group {
    pub title: String,
    pub rows: Vec<(&'static str, Stats)>,
}

pub fn print(group: &Group) {
    let Some(best) = group.rows.iter().map(|(_, stats)| stats.median).min() else {
        return;
    };
    println!("\n{}", group.title);
    println!(
        "  {:<18} {:>11} {:>11} {:>9}",
        "engine", "median", "p95", "vs best"
    );
    for (label, stats) in &group.rows {
        let ratio = stats.median.as_secs_f64() / best.as_secs_f64();
        println!(
            "  {:<18} {:>11} {:>11} {:>8.1}x  {}",
            label,
            format(stats.median),
            format(stats.p95),
            ratio,
            bar(ratio, &group.rows),
        );
    }
}

/// Bars are scaled to the slowest engine of the group.
fn bar(ratio: f64, rows: &[(&'static str, Stats)]) -> String {
    let best = rows.iter().map(|(_, s)| s.median).min().unwrap_or_default();
    let worst = rows.iter().map(|(_, s)| s.median).max().unwrap_or_default();
    let scale = worst.as_secs_f64() / best.as_secs_f64();
    let filled = ((ratio / scale) * BAR_WIDTH as f64).ceil() as usize;
    "█".repeat(filled.clamp(1, BAR_WIDTH))
}

/// What one engine's directory weighs after the same documents were stored in it.
pub struct Size {
    pub label: &'static str,
    /// While the engine is open: includes a write-ahead log or journal.
    pub open_bytes: u64,
    /// After a clean close.
    pub closed_bytes: u64,
}

pub fn print_sizes(sizes: &[Size], documents: i64) {
    println!("\ndatabase size ({documents} documents, one secondary index)");
    println!(
        "  {:<18} {:>11} {:>11} {:>14}",
        "engine", "open", "closed", "closed / doc"
    );
    for size in sizes {
        println!(
            "  {:<18} {:>11} {:>11} {:>14}",
            size.label,
            bytes(size.open_bytes),
            bytes(size.closed_bytes),
            bytes(size.closed_bytes / documents.max(1) as u64),
        );
    }
}

pub fn print_wins(groups: &[Group]) {
    println!("\nfastest per benchmark");
    let mut wins: Vec<(&str, usize)> = Vec::new();
    for group in groups {
        let Some((label, _)) = group.rows.iter().min_by_key(|(_, stats)| stats.median) else {
            continue;
        };
        match wins.iter_mut().find(|(name, _)| name == label) {
            Some((_, count)) => *count += 1,
            None => wins.push((label, 1)),
        }
    }
    for (label, count) in wins {
        println!("  {label:<18} {count} of {}", groups.len());
    }
}

fn format(duration: Duration) -> String {
    let nanos = duration.as_nanos() as f64;
    match nanos {
        n if n < 1_000.0 => format!("{n:.0} ns"),
        n if n < 1_000_000.0 => format!("{:.1} µs", n / 1_000.0),
        n if n < 1_000_000_000.0 => format!("{:.2} ms", n / 1_000_000.0),
        n => format!("{:.2} s", n / 1_000_000_000.0),
    }
}

fn bytes(count: u64) -> String {
    let count = count as f64;
    match count {
        c if c < 1024.0 => format!("{c:.0} B"),
        c if c < 1024.0 * 1024.0 => format!("{:.1} KiB", c / 1024.0),
        c => format!("{:.1} MiB", c / (1024.0 * 1024.0)),
    }
}
