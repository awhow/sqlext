#[derive(sqlext::ToRow)]
#[sqlext(table = "a")]
#[sqlext(table = "b")]
struct Row {
    id: i64,
}

fn main() {}
