//! Load tests of the processor and memory, with std only. Every piece of work has a known
//! answer, so a wrong result means unstable hardware, not a bug in the test.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// One fixed piece of integer and floating-point work, about a millisecond on a recent core.
pub fn chunk(seed: u64) -> u64 {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut h = seed ^ 0xD1B5_4A32_D192_ED03;
    let mut f = 1.0f64 + (seed % 97) as f64 / 97.0;
    for _ in 0..(1 << 18) {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        h = (h ^ x).wrapping_mul(0x2545_F491_4F6C_DD1D).rotate_left(29);
        // Stays between 1 and 2, so it never overflows and every step is exact to the bit.
        f = f * 1.000_000_7 + 0.000_000_3;
        if f >= 2.0 {
            f *= 0.5;
        }
    }
    h ^ f.to_bits()
}

pub struct CpuRun {
    /// Pieces of work per second, all threads together.
    pub score: f64,
    pub errors: u64,
}

const SEEDS: u64 = 16;

/// Runs `chunk` on `threads` threads for `dur`, checking every answer.
pub fn cpu(threads: usize, dur: Duration, stop: &AtomicBool) -> CpuRun {
    let expected: Vec<u64> = (0..SEEDS).map(chunk).collect();
    let done = AtomicU64::new(0);
    let errors = AtomicU64::new(0);
    let start = Instant::now();
    std::thread::scope(|s| {
        for t in 0..threads.max(1) {
            let (expected, done, errors) = (&expected, &done, &errors);
            s.spawn(move || {
                let mut i = t as u64;
                while start.elapsed() < dur && !stop.load(Ordering::Relaxed) {
                    let seed = i % SEEDS;
                    if chunk(seed) != expected[seed as usize] {
                        errors.fetch_add(1, Ordering::Relaxed);
                    }
                    done.fetch_add(1, Ordering::Relaxed);
                    i += 1;
                }
            });
        }
    });
    CpuRun { score: done.into_inner() as f64 / start.elapsed().as_secs_f64(), errors: errors.into_inner() }
}

/// Reading speed of main memory, GB/s, best of three passes over `mb` megabytes.
pub fn memory_read(threads: usize, mb: usize) -> Option<f64> {
    let words = mb * 1024 * 1024 / 8;
    let mut data: Vec<u64> = Vec::new();
    data.try_reserve_exact(words).ok()?;
    data.extend((0..words as u64).map(|i| i.wrapping_mul(31)));
    let part = words.div_ceil(threads.max(1));
    let mut best = 0.0f64;
    for _ in 0..3 {
        let start = Instant::now();
        let sum: u64 = std::thread::scope(|s| {
            let jobs: Vec<_> = data.chunks(part).map(|c| s.spawn(move || c.iter().fold(0u64, |a, &b| a.wrapping_add(b)))).collect();
            jobs.into_iter().map(|j| j.join().unwrap_or(0)).fold(0, u64::wrapping_add)
        });
        std::hint::black_box(sum);
        best = best.max((words * 8) as f64 / start.elapsed().as_secs_f64() / 1e9);
    }
    Some(best)
}

/// Time to fetch one random cache line from main memory, nanoseconds.
pub fn memory_latency(mb: usize) -> Option<f64> {
    const LINE: usize = 8; // u64 slots per 64-byte line
    let lines = mb * 1024 * 1024 / 64;
    let mut next: Vec<u64> = Vec::new();
    next.try_reserve_exact(lines * LINE).ok()?;
    next.resize(lines * LINE, 0);
    // Sattolo's shuffle: one cycle through every line, so the chase visits them all.
    let mut order: Vec<u32> = (0..lines as u32).collect();
    let mut rng = 0x2545_F491_4F6C_DD1Du64;
    for i in (1..lines).rev() {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        order.swap(i, (rng % i as u64) as usize);
    }
    for i in 0..lines {
        next[i * LINE] = (order[i] as usize * LINE) as u64;
    }
    let steps = 20_000_000usize;
    let mut at = 0usize;
    let start = Instant::now();
    for _ in 0..steps {
        at = next[at] as usize;
    }
    std::hint::black_box(at);
    Some(start.elapsed().as_secs_f64() * 1e9 / steps as f64)
}

/// Writes patterns over `mb` megabytes and reads them back until `dur` ends. Returns the bad
/// words found and the passes made over the whole block.
pub fn memory_errors(threads: usize, mb: usize, dur: Duration, stop: &AtomicBool) -> Option<(u64, u32)> {
    let words = mb * 1024 * 1024 / 8;
    let mut data: Vec<u64> = Vec::new();
    data.try_reserve_exact(words).ok()?;
    data.resize(words, 0);
    let part = words.div_ceil(threads.max(1));
    let start = Instant::now();
    let mut errors = 0u64;
    let mut passes = 0u32;
    let patterns = [0x5555_5555_5555_5555u64, 0xAAAA_AAAA_AAAA_AAAA, 0, u64::MAX];
    while passes == 0 || (start.elapsed() < dur && !stop.load(Ordering::Relaxed)) {
        let p = patterns[passes as usize % patterns.len()];
        // Each word also gets its own address mixed in, so a stuck address line shows up.
        let value = |i: usize| p ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        errors += std::thread::scope(|s| {
            let jobs: Vec<_> = data
                .chunks_mut(part)
                .enumerate()
                .map(|(n, c)| {
                    s.spawn(move || {
                        let base = n * part;
                        for (i, w) in c.iter_mut().enumerate() {
                            *w = value(base + i);
                        }
                        // Keeps the compiler from assuming the words still hold what was written.
                        std::hint::black_box(&mut *c);
                        c.iter().enumerate().filter(|&(i, &w)| w != value(base + i)).count() as u64
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap_or(0)).sum::<u64>()
        });
        passes += 1;
    }
    Some((errors, passes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_is_fixed_and_checked() {
        assert_eq!(chunk(3), chunk(3));
        assert_ne!(chunk(3), chunk(4));
        let stop = AtomicBool::new(false);
        let run = cpu(2, Duration::from_millis(200), &stop);
        assert!(run.score > 0.0);
        assert_eq!(run.errors, 0);
        assert_eq!(memory_errors(2, 8, Duration::ZERO, &stop), Some((0, 1)));
        assert!(memory_read(2, 16).unwrap() > 0.0);
        assert!(memory_latency(8).unwrap() > 0.0);
    }
}
