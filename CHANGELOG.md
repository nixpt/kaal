# Changelog

All notable changes to `kaal` are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). Releases before 0.5.0 predate this
file.

## [Unreleased]

### Added

- Optional `rand` feature (rand 0.9): `StandardUniform` for `Timestamp`, `Date`
  and `NaiveDateTime`, and `SampleUniform` for all three, so
  `rng.random_range(low..=high)` works with exclusive and inclusive bounds.
  Empty and reversed ranges are rejected.
- CI runs `cargo fmt --check`, a feature-combination matrix over `std`, `serde`
  and `rand` (also on a bare-metal target where `std` is off), and the MSRV
  build.
- `Interval`: half-open ranges over instants, `start..end`, with construction
  (`new`, `empty`, `from_start`, `from_end`), bounds and `duration`, set
  operations (`contains`, `contains_interval`, `intersects`, `intersection`,
  `merge`, `convex_hull`), shifting (`shift_by`), stepping (`iter_by`) and
  consecutive pieces (`chunks`).
- `Timeline`: canonical sets of instants stored as sorted, disjoint,
  non-touching intervals, with insertion and removal (merging overlapping or
  touching segments and splitting covered ones), `contains`,
  `contains_interval`, `start`/`end`, covered `duration`, interior `gaps`,
  `bounding_interval`, `union`/`intersection`/`difference`/
  `symmetric_difference`, `is_subset`/`is_superset`/`is_disjoint`/`intersects`,
  a bounded `complement`, shifting and iteration. Set operations merge the
  sorted segment lists in linear time; building from an iterator sorts and
  merges in `O(n log n)`.
- serde support for `Interval` (as `{start, end}`) and `Timeline` (as an array
  of those in canonical order); timeline deserialization rejects empty,
  unsorted, overlapping or touching segments.
