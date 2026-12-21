use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub struct Stats {
    pub median: Duration,
    pub p95: Duration,
}

const WARMUP: usize = 3;

/// Times `routine` once per sample. `setup` runs before each sample and is not timed.
pub fn measure<S, E>(
    samples: usize,
    setup: impl FnMut() -> Result<S, E>,
    routine: impl FnMut(S) -> Result<(), E>,
) -> Result<Stats, E> {
    measure_with_teardown(samples, setup, routine, |()| Ok(()))
}

/// Like [`measure`], for a routine that produces something (an open engine) which `teardown`
/// releases after the clock has stopped.
pub fn measure_with_teardown<S, R, E>(
    samples: usize,
    mut setup: impl FnMut() -> Result<S, E>,
    mut routine: impl FnMut(S) -> Result<R, E>,
    mut teardown: impl FnMut(R) -> Result<(), E>,
) -> Result<Stats, E> {
    let mut times = Vec::with_capacity(samples);
    for round in 0..WARMUP + samples {
        let input = setup()?;
        let start = Instant::now();
        let output = routine(input)?;
        let elapsed = start.elapsed();
        teardown(output)?;
        if round >= WARMUP {
            times.push(elapsed);
        }
    }
    times.sort();
    Ok(Stats {
        median: percentile(&times, 50),
        p95: percentile(&times, 95),
    })
}

fn percentile(sorted: &[Duration], percent: usize) -> Duration {
    let index = (sorted.len() * percent).div_ceil(100).saturating_sub(1);
    sorted[index]
}
