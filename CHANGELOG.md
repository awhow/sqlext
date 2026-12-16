# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- Rewrote the README: documented `#[sqlext(pkey)]` and every generated
  method, added an attribute reference, a `Delete` example, a note on
  Postgres placeholders, and known caveats.
- Added this changelog.

## [0.2.2] - 2026-09-14

### Removed

- The `values()`, `pkey_values()` and `data_values()` methods on `ToRow`.
  They were exposed before they were ready, and are now commented out
  until they are finished.

## [0.2.1] - 2026-08-28

### Changed

- `sqlext-derive` now reports an unknown `#[sqlext(...)]` attribute as a
  compile error instead of ignoring it.
- `sqlext-derive` reports every problem (unsupported input, malformed
  attributes) as a compile error instead of panicking.
- Enabled strict workspace lints: clippy `pedantic` and `nursery`, plus a
  ban on panics, `unwrap`/`expect`, indexing and unchecked arithmetic.

## [0.2.0] - 2026-08-11

### Added

- `#[sqlext(pkey)]` field attribute to mark primary-key columns.
- `ToRow::pkey_columns()` and `ToRow::pkey_bind()` for the primary-key
  columns, useful for `DELETE` and `UPDATE ... WHERE`.
- `ToRow::data_columns()` and `ToRow::data_bind()` for the remaining
  columns.

## [0.1.0] - 2026-05-14

### Added

- `ToRow<DB>` trait with `table_name()`, `columns()` and `bind()`.
- `#[derive(ToRow)]`, generating impls for `sqlx::Postgres` and
  `sqlx::Sqlite`.
- `#[sqlext(table = "...")]` struct attribute to set the table name.
- `#[sqlext(column = "...")]` field attribute to set a column name.
- `#[sqlext(skip)]` field attribute to leave a field out.

[Unreleased]: https://github.com/awhow/sqlext/compare/d0293c9...HEAD
[0.2.2]: https://github.com/awhow/sqlext/compare/e53845d...d0293c9
[0.2.1]: https://github.com/awhow/sqlext/compare/8ee2578...e53845d
[0.2.0]: https://github.com/awhow/sqlext/compare/fe5d1a9...8ee2578
[0.1.0]: https://github.com/awhow/sqlext/commits/fe5d1a9
