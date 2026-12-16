# sqlext

Small extensions for [SQLx](https://github.com/launchbadge/sqlx).

The workspace contains two crates:

| Crate           | Contents                                   |
| --------------- | ------------------------------------------ |
| `sqlext`        | The `ToRow<DB>` trait                      |
| `sqlext-derive` | `#[derive(ToRow)]`, which implements it    |

`ToRow` describes how a struct maps to a table row: the table name, the
column names, and how to bind the struct's fields to a query. You write the
SQL; `ToRow` supplies the names and the bindings.

## Installation

```toml
[dependencies]
sqlext = { git = "https://github.com/awhow/sqlext" }
sqlext-derive = { git = "https://github.com/awhow/sqlext" }
sqlx = { version = "0.8", features = ["postgres", "sqlite"] }
```

> **Note:** the derive currently generates impls for both `sqlx::Postgres`
> and `sqlx::Sqlite`, so `sqlx` must be a direct dependency of your crate
> with both the `postgres` and `sqlite` features enabled.

## Deriving `ToRow`

```rust
use sqlext_derive::ToRow;
use sqlx::FromRow;
use uuid::Uuid;

#[derive(FromRow, Debug, Clone, ToRow)]
pub struct Employee {
    #[sqlext(pkey)]
    pub id: Uuid,
    pub name: String,
}
```

This generates, for each supported database:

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
| `#[sqlext(table = "employees")]` | struct | Table name. Defaults to the struct name in lowercase.     |
| `#[sqlext(column = "emp_name")]` | field  | Column name. Defaults to the field name.                  |
| `#[sqlext(pkey)]`                | field  | Marks the column as part of the primary key.              |
| `#[sqlext(skip)]`                | field  | Leaves the field out of every column list and binding.    |

Attributes can be combined: `#[sqlext(pkey, column = "employee_id")]`.
An unknown attribute is a compile error.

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

Only structs with named fields are supported.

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

## Caveats

- Table and column names are inserted into SQL as-is, without quoting. Names
  that are reserved words (such as `user` or `order`) need an explicit
  `table`/`column` attribute with the quoting your database expects, for
  example `#[sqlext(table = "\"user\"")]`.
- Generic structs and structs with lifetime parameters aren't supported yet.

## Changelog

See [CHANGELOG.md](CHANGELOG.md).
