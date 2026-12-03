//! `Timeline` set algebra against a per-second boolean model, plus the full
//! timestamp range and a (ignored by default) scaling check.

use kaal::{Interval, Span, Timeline, Timestamp};

const N: i64 = 40;

/// xorshift64, so the cases are the same on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: i64) -> i64 {
        (self.next() % n as u64) as i64
    }

    /// An ordered pair in `0..=N`.
    fn range(&mut self) -> (i64, i64) {
        let a = self.below(N + 1);
        let b = self.below(N + 1);
        if a <= b { (a, b) } else { (b, a) }
    }
}

fn at(secs: i64) -> Timestamp {
    Timestamp::from_secs(secs).unwrap()
}

fn iv(start: i64, end: i64) -> Interval {
    Interval::new(at(start), at(end)).unwrap()
}

/// A random timeline and the set of seconds `0..N` it covers.
fn random_timeline(rng: &mut Rng) -> (Timeline, Vec<bool>) {
    let mut set = vec![false; N as usize];
    let mut timeline = Timeline::new();
    let mut intervals = Vec::new();
    for _ in 0..rng.below(6) {
        let (a, b) = rng.range();
        set[a as usize..b as usize].fill(true);
        intervals.push(iv(a, b));
    }
    // Build through FromIterator and through insert, which must agree.
    let collected: Timeline = intervals.iter().copied().collect();
    for interval in intervals {
        timeline.insert(interval);
    }
    assert_eq!(timeline, collected);
    if rng.below(2) == 0 {
        let (a, b) = rng.range();
        set[a as usize..b as usize].fill(false);
        timeline.remove(iv(a, b));
    }
    (timeline, set)
}

fn assert_canonical(timeline: &Timeline) {
    let segments: Vec<_> = timeline.segments().collect();
    for segment in &segments {
        assert!(!segment.is_empty(), "{timeline:?}");
    }
    for pair in segments.windows(2) {
        assert!(pair[0].end() < pair[1].start(), "{timeline:?}");
    }
}

/// The canonical timeline of a boolean model, built run by run.
fn from_model(set: &[bool]) -> Timeline {
    let mut timeline = Timeline::new();
    let mut i = 0;
    while i < set.len() {
        if set[i] {
            let start = i;
            while i < set.len() && set[i] {
                i += 1;
            }
            timeline.insert(iv(start as i64, i as i64));
        } else {
            i += 1;
        }
    }
    timeline
}

fn check(timeline: &Timeline, set: &[bool], what: &str) {
    assert_canonical(timeline);
    for i in 0..N {
        assert_eq!(
            timeline.contains(at(i)),
            set[i as usize],
            "{what} at {i}: {timeline:?}"
        );
    }
    let covered = set.iter().filter(|x| **x).count() as i64;
    assert_eq!(timeline.duration(), Span::seconds(covered), "{what}");
    assert_eq!(timeline, &from_model(set), "{what}: not canonical");
    let gaps: i64 = timeline
        .gaps()
        .map(|gap| gap.duration().num_seconds())
        .sum();
    if let Some(bounds) = timeline.bounding_interval() {
        assert_eq!(gaps + covered, bounds.duration().num_seconds(), "{what}");
    }
}

#[test]
fn algebra_matches_the_model() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let bounds = iv(0, N);
    for _ in 0..20_000 {
        let (a, sa) = random_timeline(&mut rng);
        let (b, sb) = random_timeline(&mut rng);
        let (c, _) = random_timeline(&mut rng);
        check(&a, &sa, "a");

        let zip = |f: fn(bool, bool) -> bool| -> Vec<bool> {
            sa.iter().zip(&sb).map(|(x, y)| f(*x, *y)).collect()
        };
        let union = zip(|x, y| x || y);
        let inter = zip(|x, y| x && y);
        let diff = zip(|x, y| x && !y);
        let xor = zip(|x, y| x != y);
        let not_a: Vec<bool> = sa.iter().map(|x| !x).collect();

        check(&a.union(&b), &union, "union");
        check(&a.intersection(&b), &inter, "intersection");
        check(&a.difference(&b), &diff, "difference");
        check(&a.symmetric_difference(&b), &xor, "symmetric difference");
        check(&a.complement(bounds), &not_a, "complement");

        assert_eq!(a.intersects(&b), inter.iter().any(|x| *x));
        assert_eq!(a.is_disjoint(&b), !inter.iter().any(|x| *x));
        assert_eq!(a.is_subset(&b), diff.iter().all(|x| !x));
        assert_eq!(a.is_superset(&b), b.is_subset(&a));

        assert_eq!(a.union(&b.union(&c)), a.union(&b).union(&c));
        assert_eq!(
            a.intersection(&b.intersection(&c)),
            a.intersection(&b).intersection(&c)
        );
        let (na, nb) = (a.complement(bounds), b.complement(bounds));
        assert_eq!(a.union(&b).complement(bounds), na.intersection(&nb));
        assert_eq!(a.intersection(&b).complement(bounds), na.union(&nb));
        assert_eq!(a.union(&a), a);
        assert_eq!(a.intersection(&a), a);
        assert!(a.difference(&a).is_empty());
        assert_eq!(na.complement(bounds), a);

        // Extend agrees with building from scratch.
        let mut extended = a.clone();
        extended.extend(b.segments());
        assert_eq!(extended, a.union(&b));

        let (p, q) = rng.range();
        if p < q {
            assert_eq!(
                a.contains_interval(iv(p, q)),
                (p..q).all(|i| sa[i as usize]),
                "{a:?} {p} {q}"
            );
        }
    }
}

#[test]
fn full_range_does_not_overflow() {
    let full = Interval::new(Timestamp::MIN, Timestamp::MAX).unwrap();
    let whole = Timeline::from(full);
    assert!(whole.complement(full).is_empty());
    assert!(whole.contains(Timestamp::MIN));
    assert!(!whole.contains(Timestamp::MAX), "the end is excluded");
    assert_eq!(whole.union(&whole), whole);
    assert!(whole.difference(&whole).is_empty());

    let split = Timeline::from_intervals([
        Interval::new(Timestamp::MIN, at(0)).unwrap(),
        Interval::new(at(1), Timestamp::MAX).unwrap(),
    ]);
    assert_eq!(split.segment_count(), 2);
    assert_eq!(
        split.complement(full),
        Timeline::from(Interval::new(at(0), at(1)).unwrap())
    );
    assert_eq!(split.union(&split.complement(full)), whole);
    assert_eq!(split.duration() + Span::seconds(1), full.duration());
    // Shifting past either end of the range is refused, not wrapped.
    assert!(split.shift_by(Span::seconds(1)).is_none());
    assert!(split.shift_by(Span::seconds(-1)).is_none());
}

/// Two 80 000-segment timelines whose segments interleave; run with
/// `cargo test --release -- --ignored --nocapture` to see the timings.
#[test]
#[ignore = "timing check"]
fn set_operations_scale_linearly() {
    let n = 80_000i64;
    let a: Timeline = (0..n).map(|i| iv(4 * i + 2, 4 * i + 3)).collect();
    // Built in descending order on purpose.
    let b: Timeline = (0..n).map(|i| iv(4 * (n - i), 4 * (n - i) + 1)).collect();
    assert_eq!(a.segment_count() as i64, n);

    let start = std::time::Instant::now();
    let union = b.union(&a);
    println!("union: {:?}", start.elapsed());
    assert_eq!(union.segment_count() as i64, 2 * n);

    let start = std::time::Instant::now();
    let inter = a.intersection(&b);
    println!("intersection: {:?}", start.elapsed());
    assert!(inter.is_empty());

    let start = std::time::Instant::now();
    let diff = a.difference(&b);
    println!("difference: {:?}", start.elapsed());
    assert_eq!(diff, a);

    let start = std::time::Instant::now();
    let xor = a.symmetric_difference(&b);
    println!("symmetric difference: {:?}", start.elapsed());
    assert_eq!(xor, union);

    let start = std::time::Instant::now();
    assert!(union.is_superset(&a));
    println!("is_superset: {:?}", start.elapsed());
}
