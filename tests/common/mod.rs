//! Shared helpers: a small deterministic PRNG and case counting.
#![allow(dead_code)]

use std::sync::atomic::{AtomicU64, Ordering};

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15)
    }
    pub fn next(&mut self) -> u64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in `0..n` (n > 0).
    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    /// Uniform in `lo..=hi`.
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo) as u64 + 1)) as i64
    }
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }
    /// Pick a `&str`. The explicit return type keeps inference from choosing
    /// `T = str` in `push_str` position, which older compilers (1.74) do.
    pub fn pick_str<'a>(&mut self, items: &'a [&'a str]) -> &'a str {
        items[self.below(items.len() as u64) as usize]
    }
}

/// Number of cases per test; override with `KAAL_DIFF_CASES`.
pub fn cases() -> u64 {
    std::env::var("KAAL_DIFF_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_000)
}

static TOTAL: AtomicU64 = AtomicU64::new(0);

pub fn report(name: &str, n: u64) {
    TOTAL.fetch_add(n, Ordering::Relaxed);
    println!("DIFF-CASES {name} {n}");
}
