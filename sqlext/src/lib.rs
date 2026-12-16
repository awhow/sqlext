//! Extensions for [SQLx](https://docs.rs/sqlx).
//!
//! The [`ToRow`] trait describes how a struct maps to a table row. Derive it
//! with `#[derive(ToRow)]` (enabled by the default `derive` feature).

/// The `sqlx` version this crate is built against. The derive macro refers
/// to `sqlx` through this re-export, so your crate doesn't need its own
/// `sqlx` dependency for the generated code to compile.
pub use sqlx;

#[cfg(feature = "derive")]
pub use sqlext_derive::ToRow;

use sqlx::database::Database;
use sqlx::query::Query;

pub trait ToRow<DB>
where
    DB: Database,
{
    /// Name of table in SQL database
    fn table_name() -> &'static str;

    /// List of all column names for table, in struct field order
    ///
    /// Contains every column of `pkey_columns()` and `data_columns()`,
    /// interleaved in field order rather than one list after the other.
    fn columns() -> &'static [&'static str];

    /// Query binding for all columns
    fn bind<'q>(
        &'q self,
        query: Query<'q, DB, DB::Arguments<'q>>,
    ) -> Query<'q, DB, DB::Arguments<'q>>;

    /// List of primary key column names
    fn pkey_columns() -> &'static [&'static str];

    /// Query binding for only pkey columns
    fn pkey_bind<'q>(
        &'q self,
        query: Query<'q, DB, DB::Arguments<'q>>,
    ) -> Query<'q, DB, DB::Arguments<'q>>;

    /// List of non-primary-key column names
    fn data_columns() -> &'static [&'static str];

    /// Query binding for only non-primary-key columns
    fn data_bind<'q>(
        &'q self,
        query: Query<'q, DB, DB::Arguments<'q>>,
    ) -> Query<'q, DB, DB::Arguments<'q>>;
}
