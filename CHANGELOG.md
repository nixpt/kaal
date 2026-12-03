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
