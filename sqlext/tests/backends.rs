//! Compile-time checks that the derive implements `ToRow` for each backend
//! whose types can encode the struct's fields.

use sqlext::ToRow;
use sqlx::{Postgres, Sqlite};

const fn implements<DB: sqlx::Database, T: ToRow<DB>>() {}

#[derive(ToRow)]
struct Owned {
    #[sqlext(pkey)]
    _id: i64,
    _name: String,
}

#[test]
fn owned_fields_implement_every_backend() {
    implements::<Postgres, Owned>();
    implements::<Sqlite, Owned>();
}

/// `Vec<i64>` maps to a Postgres array; SQLite has no encoding for it, so
/// only `ToRow<Postgres>` is implemented. Using it with SQLite is a compile
/// error: "the trait bound `Vec<i64>: sqlx::Type<Sqlite>` is not satisfied".
#[derive(ToRow)]
struct PgOnly {
    _ids: Vec<i64>,
}

#[test]
fn backend_specific_field_types() {
    implements::<Postgres, PgOnly>();
}

/// Borrowed fields work with Postgres. (SQLite only encodes `&'q str` for the
/// query's own lifetime, so the derive can't implement `ToRow<Sqlite>` here.)
#[derive(ToRow)]
struct Borrowed<'a> {
    _name: &'a str,
}

#[test]
fn lifetime_parameters() {
    implements::<Postgres, Borrowed<'static>>();
}

/// Generic parameters named like the ones a derive might use internally.
#[derive(ToRow)]
#[allow(clippy::upper_case_acronyms)]
struct Clash<'q, DB, Q>
where
    Q: Copy,
{
    _a: &'q str,
    _db: DB,
    _q: Q,
}

#[test]
fn generic_names_do_not_clash() {
    implements::<Postgres, Clash<'static, i32, i64>>();
}
