# sqlext

Small extensions for [SQLx](https://github.com/launchbadge/sqlx).

The workspace contains two crates:

| Crate           | Contents                                   |
| --------------- | ------------------------------------------ |
| `sqlext`        | The `ToRow<DB>` trait, and re-exports of `sqlx` and the derive |
| `sqlext-derive` | `#[derive(ToRow)]`, which implements it                        |

Depend on `sqlext` only; it re-exports the derive (through the default
`derive` feature).

`ToRow` describes how a struct maps to a table row: the table name, the
column names, and how to bind the struct's fields to a query. You write the
SQL; `ToRow` supplies the names and the bindings.

## Installation

```toml
[dependencies]
sqlext = { git = "https://github.com/awhow/sqlext" }
sqlx = { version = "0.8", features = ["sqlite", "runtime-tokio"] }
```

Enable whichever `sqlx` database features you use. The derive works with
any SQLx backend, and the generated code refers to `sqlx` through
`sqlext::sqlx`, so it doesn't depend on how your crate names its `sqlx`
dependency.

## Deriving `ToRow`

```rust
use sqlext::ToRow;
use sqlx::FromRow;
use uuid::Uuid;

#[derive(FromRow, Debug, Clone, ToRow)]
pub struct Employee {
    #[sqlext(pkey)]
    pub id: Uuid,
    pub name: String,
}
```

This generates one generic impl, `ToRow<DB>` for every SQLx database `DB`
that can encode all of the struct's (non-skipped) field types. Here, `Uuid`
and `String` work with Postgres and SQLite, so `Employee` implements both
`ToRow<Postgres>` and `ToRow<Sqlite>`. The impl provides:

| Method           | Returns                                                     |
| ---------------- | ----------------------------------------------------------- |
| `table_name()`   | `"employee"`                                                |
| `columns()`      | `["id", "name"]` (all columns)                              |
| `pkey_columns()` | `["id"]` (fields marked `#[sqlext(pkey)]`)                  |
| `data_columns()` | `["name"]` (every other column)                             |
| `bind(q)`        | `q` with every column bound, in `columns()` order           |
| `pkey_bind(q)`   | `q` with the primary-key columns bound                      |
| `data_bind(q)`   | `q` with the non-primary-key columns bound                  |

`columns()` is always `pkey_columns()` and `data_columns()` interleaved in
field order, and each `*_bind` method binds in the same order as its matching
`*_columns` method.

### Attributes

| Attribute                        | Where  | Effect                                                    |
| -------------------------------- | ------ | --------------------------------------------------------- |
| `#[sqlext(table = "employees")]` | struct | Table name. Defaults to the struct name in `snake_case` (`EmployeeRecord` → `employee_record`). |
| `#[sqlext(quote)]`               | struct | Wraps the table and column names in double quotes. See [Reserved words](#reserved-words). |
| `#[sqlext(column = "emp_name")]` | field  | Column name. Defaults to the field name.                  |
| `#[sqlext(pkey)]`                | field  | Marks the column as part of the primary key.              |
| `#[sqlext(skip)]`                | field  | Leaves the field out of every column list and binding.    |

Attributes can be combined: `#[sqlext(pkey, column = "employee_id")]`.
An unknown or repeated attribute is a compile error, as is `skip` together
with `pkey` or `column`.

```rust
#[derive(FromRow, Debug, Clone, ToRow)]
#[sqlext(table = "employees")]
pub struct Employee {
    #[sqlext(pkey)]
    pub id: Uuid,

    #[sqlext(column = "employee_name")]
    pub name: String,

    #[sqlext(skip)]
    #[sqlx(skip)]
    pub nick_name: String,
}
```

Only structs with named fields are supported. Generic structs and structs
with lifetime parameters work too:

```rust
#[derive(ToRow)]
struct Tagged<T> {
    #[sqlext(pkey)]
    id: i64,
    value: T,
}
```

## Using `ToRow`

`ToRow` doesn't run queries itself. A typical pattern is to write small
traits on top of it. The examples below use SQLite, whose placeholders are
`?`. For Postgres, use numbered placeholders (`$1`, `$2`, …) instead.

### Insert

```rust
use async_trait::async_trait;
use sqlext::ToRow;
use sqlx::{Pool, Sqlite};

#[async_trait]
pub trait Insert: ToRow<Sqlite> + Send + Sync {
    async fn insert(&self, pool: &Pool<Sqlite>) -> Result<(), sqlx::Error> {
        let columns = <Self as ToRow<Sqlite>>::columns();
        let placeholders = vec!["?"; columns.len()].join(", ");

        let sql = format!(
            "INSERT INTO {} ({}) VALUES ({})",
            <Self as ToRow<Sqlite>>::table_name(),
            columns.join(", "),
            placeholders,
        );

        let query = <Self as ToRow<Sqlite>>::bind(self, sqlx::query(&sql));
        query.execute(pool).await?;
        Ok(())
    }
}
```

### Delete

```rust
#[async_trait]
pub trait Delete: ToRow<Sqlite> + Send + Sync {
    async fn delete(&self, pool: &Pool<Sqlite>) -> Result<(), sqlx::Error> {
        let condition = <Self as ToRow<Sqlite>>::pkey_columns()
            .iter()
            .map(|c| format!("{c} = ?"))
            .collect::<Vec<_>>()
            .join(" AND ");

        let sql = format!(
            "DELETE FROM {} WHERE {}",
            <Self as ToRow<Sqlite>>::table_name(),
            condition,
        );

        let query = <Self as ToRow<Sqlite>>::pkey_bind(self, sqlx::query(&sql));
        query.execute(pool).await?;
        Ok(())
    }
}
```

### Putting it together

```rust
impl Insert for Employee {}
impl Delete for Employee {}

let emp = Employee { id: Uuid::new_v4(), name: "Ada".into() };
emp.insert(&pool).await?;
emp.delete(&pool).await?;
```

### Reserved words

By default, table and column names go into SQL as-is. A name that's a
reserved word, such as a `User` struct (table `user`) or an `order` field,
produces invalid SQL. Add `#[sqlext(quote)]` to quote every name:

```rust
#[derive(ToRow)]
#[sqlext(quote)]
struct User {
    #[sqlext(pkey)]
    id: i64,
    order: i32,
}

// table_name() == r#""user""#
// columns()    == [r#""id""#, r#""order""#]
```

- A `.` in the table name separates a schema from the table, and each part
  is quoted: `#[sqlext(table = "public.user", quote)]` gives
  `"public"."user"`.
- Quoted names are case-sensitive in Postgres: `"Employee"` and `employee`
  are different tables. Default names are always lowercase, so this only
  matters for names you set with `table` or `column`.
- Double quotes are standard SQL and work with Postgres and SQLite. MySQL
  uses backticks instead, unless its `ANSI_QUOTES` mode is on.

## Caveats

- On SQLite, borrowed `&str` and `&[u8]` fields don't get a `ToRow<Sqlite>`
  impl, because SQLite only encodes them for the query's own lifetime. Use
  `String` and `Vec<u8>` instead. Postgres doesn't have this limitation.
- If a field's type can't be encoded for a database, the struct doesn't
  implement `ToRow` for it, and the compiler names the field type that's
  missing `sqlx::Encode` or `sqlx::Type`.

