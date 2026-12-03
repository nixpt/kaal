# Calendar module: status and follow-ups

The `calendar` module covers Julian, Thai Buddhist, Minguo,
Japanese eras, Bikram Sambat, tabular Islamic (civil and astronomical epochs),
Persian Solar Hijri (33-year arithmetic rule) and the Chinese lunisolar
calendar. Everything converts through `Date`; none of it is wired into
`strftime`/`parse_from_str`, and only Bikram Sambat has month names and parsing.

## Known limits

These are documented in the API docs and are not bugs to fix silently:

- **Bikram Sambat** is a table for BS 1975–2100, not a formula; dates outside the
  table return `None`.
- **Tabular Islamic** uses the 30-year arithmetic cycle, so it can differ by a
  day from the observed Umm al-Qura calendar. Civil and astronomical epochs
  differ by exactly one day.
- **Persian** uses the 33-year arithmetic rule, which can sit a day away from the
  official observational Nowruz (1 Farvardin 1403 is 2024-03-21 here, official
  2024-03-20).
- **Chinese** follows the Hong Kong Observatory tables for 1901–2100: coverage is
  1901-02-19 through 2101-01-28, leap months are explicit, and only the Mainland
  China UTC+8 variant is modelled. HKO's range ends on 2100-12-31, so the length
  of the final month of 2100 (which lies in January 2101) is the one value not
  directly read from those tables; it is 29 days.
- **Hebrew** is not implemented; it needs astronomical or tabulated data.

## Follow-ups

1. **Month names and parsing for the newer calendars.** Islamic (Muharram to Dhu
   al-Hijjah), Persian (Farvardin to Esfand) and Chinese (正月 to 腊月, with a
   leap-month marker) only have numeric constructors. Add name tables, `FromStr`
   and a display form that round-trips leap months.
2. **Split the Islamic epochs so the `Calendar` inverse is unconditional.**
   `Islamic` currently carries an epoch and `Calendar::from_gregorian` builds the
   civil one, which is documented as the lone exception to the trait's inverse
   guarantee. Separate types (or a const-generic epoch) would remove the caveat.
3. **Optional astronomical Persian calendar.** The arithmetic rule is exact and
   self-contained but drifts from official Nowruz; an equinox-based implementation
   (needs ΔT and solar longitude) could be offered alongside it.
4. **Extend the Chinese range.** HKO stops at 2100. Another official table, or an
   astronomical implementation, would cover earlier and later years; Korean and
   Vietnamese variants differ in some years and are out of scope today.
5. **Calendar formatting integration.** The calendars are standalone; `format`
   and `parse_from_str` only know `Date`. Decide whether to support calendar
   specifiers or leave conversion to the caller.
6. **More data checks for Bikram Sambat.** The table was checked against seven
   new-year anchors; an independent month-by-month source would strengthen it.
