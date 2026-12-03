# Changelog

All notable changes to `kaal` are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `Interval`: half-open ranges over instants, `start..end`, with construction
  (`new`, `empty`, `from_start`, `from_end`), bounds and `duration`, set
  operations (`contains`, `contains_interval`, `intersects`, `intersection`,
  `merge`, `convex_hull`), shifting (`shift_by`), stepping (`iter_by`) and
  consecutive pieces (`chunks`).
