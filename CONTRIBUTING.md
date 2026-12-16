# Contributing

## Running the tests

```sh
cargo test                                  # all tests
TRYBUILD=overwrite cargo test --test ui     # regenerate expected compile errors
```

The SQLite tests use an in-memory database, so no server is needed. The
Postgres tests (`sqlext/tests/postgres.rs`) run only when `DATABASE_URL` is
set, and pass without doing anything otherwise. To run them locally:

```sh
podman run -d --rm --name sqlext-pg -e POSTGRES_PASSWORD=postgres -p 5432:5432 postgres:17
DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres cargo test
podman stop sqlext-pg
```

The compile-fail tests in `sqlext/tests/ui/` compare each file's compiler
output with its `.stderr` file. If you change an error message on purpose,
regenerate them with the `TRYBUILD=overwrite` command above and review the
diff.

## Continuous integration

GitHub Actions (`.github/workflows/ci.yml`) runs formatting, clippy and every
test, including the Postgres tests against a Postgres 17 service, on each push
to `master` and each pull request. It also checks that the crates build with
the minimum supported Rust version, 1.88.

To check locally before pushing:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets
cargo test
```

The workspace denies clippy's `pedantic` and `nursery` groups, along with
panics, `unwrap`/`expect`, indexing and unchecked arithmetic (see the root
`Cargo.toml`), so any clippy warning fails the build.

## Changelog

Add user-facing changes to the `[Unreleased]` section of
[CHANGELOG.md](CHANGELOG.md).
