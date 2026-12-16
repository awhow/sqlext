//! End-to-end tests of `#[derive(ToRow)]` against a real Postgres server.
//!
//! These run only when `DATABASE_URL` is set, for example:
//!
//! ```sh
//! DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres cargo test --test postgres
//! ```
//!
//! Without it, each test prints a note and passes. Every test uses its own
//! connection and `TEMP` tables, which Postgres drops when the connection
//! closes, so tests can run in parallel and leave nothing behind.

// Tests report failures with `assert!` from functions that return `Result`.
#![allow(clippy::panic_in_result_fn)]

use sqlext::ToRow;
use sqlx::postgres::PgConnection;
use sqlx::{Connection, FromRow, Postgres};

/// Connects to `DATABASE_URL`, or returns `None` if it isn't set.
async fn connect() -> Result<Option<PgConnection>, sqlx::Error> {
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("DATABASE_URL is not set; skipping Postgres test");
        return Ok(None);
    };
    PgConnection::connect(&url).await.map(Some)
}

/// `$1, $2, ...` for each column, numbered from `numbers`, joined by `sep`.
/// With `assign`, each becomes `column = $n` instead of just `$n`.
fn numbered(
    columns: &[&str],
    numbers: &mut impl Iterator<Item = usize>,
    assign: bool,
    sep: &str,
) -> String {
    columns
        .iter()
        .zip(numbers)
        .map(|(c, n)| {
            if assign {
                format!("{c} = ${n}")
            } else {
                format!("${n}")
            }
        })
        .collect::<Vec<_>>()
        .join(sep)
}

async fn insert<T: ToRow<Postgres> + Sync>(
    conn: &mut PgConnection,
    row: &T,
) -> Result<(), sqlx::Error> {
    let sql = format!(
        "INSERT INTO {} ({}) VALUES ({})",
        T::table_name(),
        T::columns().join(", "),
        numbered(T::columns(), &mut (1..), false, ", "),
    );
    row.bind(sqlx::query(&sql)).execute(conn).await?;
    Ok(())
}

async fn update<T: ToRow<Postgres> + Sync>(
    conn: &mut PgConnection,
    row: &T,
) -> Result<(), sqlx::Error> {
    // Data columns are bound first, so they take the first numbers.
    let mut numbers = 1..;
    let sql = format!(
        "UPDATE {} SET {} WHERE {}",
        T::table_name(),
        numbered(T::data_columns(), &mut numbers, true, ", "),
        numbered(T::pkey_columns(), &mut numbers, true, " AND "),
    );
    let query = row.data_bind(sqlx::query(&sql));
    row.pkey_bind(query).execute(conn).await?;
    Ok(())
}

async fn delete<T: ToRow<Postgres> + Sync>(
    conn: &mut PgConnection,
    row: &T,
) -> Result<(), sqlx::Error> {
    let sql = format!(
        "DELETE FROM {} WHERE {}",
        T::table_name(),
        numbered(T::pkey_columns(), &mut (1..), true, " AND "),
    );
    row.pkey_bind(sqlx::query(&sql)).execute(conn).await?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow, ToRow)]
#[sqlext(table = "employees")]
struct Employee {
    #[sqlext(pkey)]
    id: i64,

    #[sqlext(column = "employee_name")]
    #[sqlx(rename = "employee_name")]
    name: String,

    age: i32,

    #[sqlext(skip)]
    #[sqlx(skip)]
    nick_name: String,
}

async fn fetch_employees(conn: &mut PgConnection) -> Result<Vec<Employee>, sqlx::Error> {
    sqlx::query_as("SELECT id, employee_name, age FROM employees ORDER BY id")
        .fetch_all(conn)
        .await
}

#[tokio::test]
async fn insert_update_delete() -> Result<(), sqlx::Error> {
    let Some(mut conn) = connect().await? else {
        return Ok(());
    };
    sqlx::query(
        "CREATE TEMP TABLE employees \
         (id BIGINT PRIMARY KEY, employee_name TEXT NOT NULL, age INTEGER NOT NULL)",
    )
    .execute(&mut conn)
    .await?;

    let mut emp = Employee {
        id: 1,
        name: "Ada".into(),
        age: 36,
        nick_name: "unused".into(),
    };
    insert(&mut conn, &emp).await?;
    let expected = Employee {
        nick_name: String::new(),
        ..emp.clone()
    };
    assert_eq!(fetch_employees(&mut conn).await?, [expected]);

    emp.name = "Ada Lovelace".into();
    emp.age = 37;
    update(&mut conn, &emp).await?;
    let expected = Employee {
        nick_name: String::new(),
        ..emp.clone()
    };
    assert_eq!(fetch_employees(&mut conn).await?, [expected]);

    delete(&mut conn, &emp).await?;
    assert_eq!(fetch_employees(&mut conn).await?, []);
    Ok(())
}

/// Primary-key and data fields interleaved, to check that the numbered
/// placeholders line up with the bind order.
#[derive(Debug, PartialEq, Eq, FromRow, ToRow)]
struct Assignment {
    #[sqlext(pkey)]
    project: String,
    role: String,
    #[sqlext(pkey)]
    person: String,
    hours: i32,
}

#[tokio::test]
async fn composite_key() -> Result<(), sqlx::Error> {
    let Some(mut conn) = connect().await? else {
        return Ok(());
    };
    sqlx::query(
        "CREATE TEMP TABLE assignment (project TEXT, role TEXT, person TEXT, hours INTEGER, \
         PRIMARY KEY (project, person))",
    )
    .execute(&mut conn)
    .await?;

    let mut row = Assignment {
        project: "apollo".into(),
        role: "lead".into(),
        person: "ada".into(),
        hours: 10,
    };
    insert(&mut conn, &row).await?;

    row.role = "advisor".into();
    row.hours = 2;
    update(&mut conn, &row).await?;

    let rows: Vec<Assignment> = sqlx::query_as("SELECT * FROM assignment")
        .fetch_all(&mut conn)
        .await?;
    assert_eq!(rows, [row]);
    Ok(())
}

/// Field types only Postgres can encode: an array and a borrowed `&str`.
#[derive(ToRow)]
#[sqlext(table = "tagged")]
struct Tagged<'a> {
    #[sqlext(pkey)]
    id: i64,
    label: &'a str,
    scores: Vec<i64>,
}

#[derive(Debug, PartialEq, Eq, FromRow)]
struct TaggedOwned {
    id: i64,
    label: String,
    scores: Vec<i64>,
}

#[tokio::test]
async fn postgres_only_field_types() -> Result<(), sqlx::Error> {
    let Some(mut conn) = connect().await? else {
        return Ok(());
    };
    sqlx::query("CREATE TEMP TABLE tagged (id BIGINT PRIMARY KEY, label TEXT, scores BIGINT[])")
        .execute(&mut conn)
        .await?;

    let label = String::from("borrowed");
    insert(
        &mut conn,
        &Tagged {
            id: 1,
            label: &label,
            scores: vec![3, 1, 4],
        },
    )
    .await?;

    let row: TaggedOwned = sqlx::query_as("SELECT * FROM tagged")
        .fetch_one(&mut conn)
        .await?;
    assert_eq!(
        row,
        TaggedOwned {
            id: 1,
            label: "borrowed".into(),
            scores: vec![3, 1, 4],
        }
    );
    Ok(())
}

/// `user` and `order` are reserved words in Postgres, so the SQL only works
/// with the names quoted.
#[derive(Debug, PartialEq, Eq, FromRow, ToRow)]
#[sqlext(quote)]
struct User {
    #[sqlext(pkey)]
    id: i64,
    order: i32,
}

#[tokio::test]
async fn quoted_names() -> Result<(), sqlx::Error> {
    let Some(mut conn) = connect().await? else {
        return Ok(());
    };
    sqlx::query(r#"CREATE TEMP TABLE "user" (id BIGINT PRIMARY KEY, "order" INTEGER NOT NULL)"#)
        .execute(&mut conn)
        .await?;

    let mut user = User { id: 1, order: 10 };
    insert(&mut conn, &user).await?;
    user.order = 20;
    update(&mut conn, &user).await?;

    let rows: Vec<User> = sqlx::query_as(r#"SELECT * FROM "user""#)
        .fetch_all(&mut conn)
        .await?;
    assert_eq!(rows, [user]);

    for row in &rows {
        delete(&mut conn, row).await?;
    }
    let count: i64 = sqlx::query_scalar(r#"SELECT COUNT(*) FROM "user""#)
        .fetch_one(&mut conn)
        .await?;
    assert_eq!(count, 0);
    Ok(())
}
