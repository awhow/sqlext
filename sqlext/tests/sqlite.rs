//! End-to-end tests of `#[derive(ToRow)]` against an in-memory SQLite database.

// Tests report failures with `assert!` from functions that return `Result`.
#![allow(clippy::panic_in_result_fn)]

use sqlext::ToRow;
use sqlx::sqlite::SqliteConnection;
use sqlx::{Connection, FromRow, Sqlite};

async fn connect() -> Result<SqliteConnection, sqlx::Error> {
    SqliteConnection::connect("sqlite::memory:").await
}

fn placeholders(n: usize) -> String {
    vec!["?"; n].join(", ")
}

fn assignments(columns: &[&str]) -> String {
    columns
        .iter()
        .map(|c| format!("{c} = ?"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn conditions(columns: &[&str]) -> String {
    columns
        .iter()
        .map(|c| format!("{c} = ?"))
        .collect::<Vec<_>>()
        .join(" AND ")
}

async fn insert<T: ToRow<Sqlite> + Sync>(
    conn: &mut SqliteConnection,
    row: &T,
) -> Result<(), sqlx::Error> {
    let sql = format!(
        "INSERT INTO {} ({}) VALUES ({})",
        T::table_name(),
        T::columns().join(", "),
        placeholders(T::columns().len()),
    );
    row.bind(sqlx::query(&sql)).execute(conn).await?;
    Ok(())
}

async fn update<T: ToRow<Sqlite> + Sync>(
    conn: &mut SqliteConnection,
    row: &T,
) -> Result<(), sqlx::Error> {
    let sql = format!(
        "UPDATE {} SET {} WHERE {}",
        T::table_name(),
        assignments(T::data_columns()),
        conditions(T::pkey_columns()),
    );
    let query = row.data_bind(sqlx::query(&sql));
    row.pkey_bind(query).execute(conn).await?;
    Ok(())
}

async fn delete<T: ToRow<Sqlite> + Sync>(
    conn: &mut SqliteConnection,
    row: &T,
) -> Result<(), sqlx::Error> {
    let sql = format!(
        "DELETE FROM {} WHERE {}",
        T::table_name(),
        conditions(T::pkey_columns()),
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

    age: i64,

    #[sqlext(skip)]
    #[sqlx(skip)]
    nick_name: String,
}

const EMPLOYEES: &str = "CREATE TABLE employees (id INTEGER PRIMARY KEY, employee_name TEXT NOT NULL, age INTEGER NOT NULL)";

fn ada() -> Employee {
    Employee {
        id: 1,
        name: "Ada".into(),
        age: 36,
        nick_name: "unused".into(),
    }
}

async fn fetch_employees(conn: &mut SqliteConnection) -> Result<Vec<Employee>, sqlx::Error> {
    sqlx::query_as("SELECT id, employee_name, age FROM employees ORDER BY id")
        .fetch_all(conn)
        .await
}

#[test]
fn metadata_follows_attributes() {
    assert_eq!(<Employee as ToRow<Sqlite>>::table_name(), "employees");
    assert_eq!(
        <Employee as ToRow<Sqlite>>::columns(),
        ["id", "employee_name", "age"]
    );
    assert_eq!(<Employee as ToRow<Sqlite>>::pkey_columns(), ["id"]);
    assert_eq!(
        <Employee as ToRow<Sqlite>>::data_columns(),
        ["employee_name", "age"]
    );
}

#[tokio::test]
async fn insert_update_delete() -> Result<(), sqlx::Error> {
    let mut conn = connect().await?;
    sqlx::query(EMPLOYEES).execute(&mut conn).await?;

    let mut emp = ada();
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

/// Primary-key and data fields interleaved, to check that each bind method
/// binds in the same order as its column list.
#[derive(Debug, PartialEq, Eq, FromRow, ToRow)]
struct Assignment {
    #[sqlext(pkey)]
    project: String,
    role: String,
    #[sqlext(pkey)]
    person: String,
    hours: i64,
}

#[tokio::test]
async fn composite_key_binds_in_column_order() -> Result<(), sqlx::Error> {
    assert_eq!(<Assignment as ToRow<Sqlite>>::table_name(), "assignment");
    assert_eq!(
        <Assignment as ToRow<Sqlite>>::columns(),
        ["project", "role", "person", "hours"],
    );
    assert_eq!(
        <Assignment as ToRow<Sqlite>>::pkey_columns(),
        ["project", "person"]
    );
    assert_eq!(
        <Assignment as ToRow<Sqlite>>::data_columns(),
        ["role", "hours"]
    );

    let mut conn = connect().await?;
    sqlx::query(
        "CREATE TABLE assignment (project TEXT, role TEXT, person TEXT, hours INTEGER, \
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

#[derive(Debug, PartialEq, Eq, FromRow, ToRow)]
#[sqlext(table = "tagged")]
struct Tagged<T> {
    #[sqlext(pkey)]
    id: i64,
    value: T,
}

#[tokio::test]
async fn generic_struct() -> Result<(), sqlx::Error> {
    let mut conn = connect().await?;
    sqlx::query("CREATE TABLE tagged (id INTEGER PRIMARY KEY, value)")
        .execute(&mut conn)
        .await?;

    insert(
        &mut conn,
        &Tagged {
            id: 1,
            value: "text".to_owned(),
        },
    )
    .await?;
    insert(
        &mut conn,
        &Tagged {
            id: 2,
            value: 42_i64,
        },
    )
    .await?;

    let text: Tagged<String> = sqlx::query_as("SELECT * FROM tagged WHERE id = 1")
        .fetch_one(&mut conn)
        .await?;
    let number: Tagged<i64> = sqlx::query_as("SELECT * FROM tagged WHERE id = 2")
        .fetch_one(&mut conn)
        .await?;
    assert_eq!(text.value, "text");
    assert_eq!(number.value, 42);
    Ok(())
}

/// A struct with no primary key and no data columns still derives.
#[derive(ToRow)]
struct Empty {
    #[sqlext(skip)]
    _ignored: u8,
}

#[test]
fn struct_with_no_columns() {
    const NONE: [&str; 0] = [];
    assert_eq!(<Empty as ToRow<Sqlite>>::columns(), NONE);
    assert_eq!(<Empty as ToRow<Sqlite>>::pkey_columns(), NONE);
    assert_eq!(<Empty as ToRow<Sqlite>>::data_columns(), NONE);
}

/// The default table name is the struct name in lowercase, without
/// underscores.
#[derive(ToRow)]
struct EmployeeRecord {
    _id: i64,
}

/// Raw identifiers lose their `r#` prefix.
#[derive(ToRow)]
struct Keyword {
    r#type: String,
}

#[test]
fn default_names() {
    assert_eq!(
        <EmployeeRecord as ToRow<Sqlite>>::table_name(),
        "employeerecord"
    );
    assert_eq!(<Keyword as ToRow<Sqlite>>::columns(), ["type"]);
    let _ = Keyword {
        r#type: String::new(),
    }
    .r#type;
}

/// `order` and `group` are reserved words in SQLite, so the SQL only works
/// with the names quoted.
#[derive(Debug, PartialEq, Eq, FromRow, ToRow)]
#[sqlext(quote)]
struct Order {
    #[sqlext(pkey)]
    id: i64,
    group: String,
}

/// The same table, schema-qualified: SQLite's main database is `main`.
#[derive(ToRow)]
#[sqlext(table = "main.order", quote)]
struct QualifiedOrder {
    #[sqlext(pkey)]
    id: i64,
    group: String,
}

#[tokio::test]
async fn quoted_names() -> Result<(), sqlx::Error> {
    assert_eq!(<Order as ToRow<Sqlite>>::table_name(), r#""order""#);
    assert_eq!(
        <Order as ToRow<Sqlite>>::columns(),
        [r#""id""#, r#""group""#]
    );
    assert_eq!(
        <QualifiedOrder as ToRow<Sqlite>>::table_name(),
        r#""main"."order""#
    );

    let mut conn = connect().await?;
    sqlx::query(r#"CREATE TABLE "order" (id INTEGER PRIMARY KEY, "group" TEXT NOT NULL)"#)
        .execute(&mut conn)
        .await?;

    let mut order = Order {
        id: 1,
        group: "a".into(),
    };
    insert(&mut conn, &order).await?;
    order.group = "b".into();
    update(&mut conn, &order).await?;
    insert(
        &mut conn,
        &QualifiedOrder {
            id: 2,
            group: "c".into(),
        },
    )
    .await?;

    let rows: Vec<Order> = sqlx::query_as(r#"SELECT * FROM "order" ORDER BY id"#)
        .fetch_all(&mut conn)
        .await?;
    assert_eq!(
        rows,
        [
            order,
            Order {
                id: 2,
                group: "c".into()
            }
        ]
    );

    for row in &rows {
        delete(&mut conn, row).await?;
    }
    let count: i64 = sqlx::query_scalar(r#"SELECT COUNT(*) FROM "order""#)
        .fetch_one(&mut conn)
        .await?;
    assert_eq!(count, 0);
    Ok(())
}
