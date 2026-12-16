# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Postgres integration tests (`tests/postgres.rs`), which run when
  `DATABASE_URL` is set.
- `CONTRIBUTING.md` with how to run the tests.
- GitHub Actions CI: formatting, clippy, all tests (with a Postgres
  service), and a build check on Rust 1.88.

## [0.3.1] - 2026-12-15

### Changed

- Declared the minimum supported Rust version, 1.88 (`rust-version` in
  both crates). Older toolchains now get a clear error instead of syntax
  errors.
- Corrected the `ToRow::columns()` docs: columns are in struct field order,
  not primary-key columns followed by data columns.

### Removed

- The unused `convert_case` dependency of `sqlext-derive`.
- Commented-out `values()`, `pkey_values()` and `data_values()` from the
  `ToRow` trait. They were never part of the public API.

## [0.3.0] - 2026-12-15

### Added

- `sqlext` re-exports `sqlx` (`sqlext::sqlx`) and, through the new default
  `derive` feature, `#[derive(ToRow)]`. Depending on `sqlext` alone is now
  enough.
- `#[derive(ToRow)]` supports generic structs and structs with lifetime
  parameters.
- Tests: SQLite integration tests, backend compile checks, and trybuild
  compile-fail tests for the derive's errors.

### Changed

- **Breaking:** the derive now generates one generic impl,
  `impl<DB: Database> ToRow<DB>`, bounded on every field type implementing
  `sqlx::Encode` and `sqlx::Type` for `DB`, in place of separate impls for
  Postgres and SQLite. It works with any SQLx backend (including MySQL),
  and no longer requires both the `postgres` and `sqlite` features of sqlx.
  A struct whose fields a backend can't encode no longer implements
  `ToRow` for that backend.
- **Breaking:** the generated code refers to `::sqlext::sqlx` instead of
  `::sqlx`, so `sqlext` must be a dependency of any crate that uses the
  derive.
- **Breaking:** these are now compile errors: a repeated `table`, `column`,
  `pkey` or `skip` option; `skip` combined with `pkey` or `column`; and a
  struct-level `#[sqlext]` or `#[sqlext = ...]` that was previously ignored.
- Rewrote the README: documented `#[sqlext(pkey)]` and every generated
  method, added an attribute reference, a `Delete` example, a note on
  Postgres placeholders, and known caveats.
- Added this changelog.

### Known limitations

- On SQLite, borrowed `&str` and `&[u8]` fields don't get a `ToRow<Sqlite>`
  impl, because sqlx only encodes them for the query's own lifetime.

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

[Unreleased]: https://github.com/awhow/sqlext/compare/v0.3.1...HEAD
[0.3.1]: https://github.com/awhow/sqlext/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/awhow/sqlext/compare/d0293c9...v0.3.0
[0.2.2]: https://github.com/awhow/sqlext/compare/e53845d...d0293c9
[0.2.1]: https://github.com/awhow/sqlext/compare/8ee2578...e53845d
[0.2.0]: https://github.com/awhow/sqlext/compare/fe5d1a9...8ee2578
[0.1.0]: https://github.com/awhow/sqlext/commits/fe5d1a9
