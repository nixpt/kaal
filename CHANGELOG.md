# Changelog

All notable changes to `kaal` are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). Releases before the first entry
below predate this file.

## [Unreleased]

### Added

- ISO 8601 week dates: `IsoWeek`, `Date::iso_week` and
  `Date::from_iso_week_date`, with `%G`/`%g`/`%V`/`%u`/`%w` in formatting and
  strptime parsing. Week-date parsing checks consistency with any calendar
  fields in the same format. A week date whose day is outside the supported
  range, or whose week the year does not have, is an error. At the range ends
  the ISO year can be one outside the supported calendar years
  (`+262142-12-31` is in `+262143-W01`).
