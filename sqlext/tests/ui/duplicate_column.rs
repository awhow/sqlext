#[derive(sqlext::ToRow)]
struct Row {
    #[sqlext(column = "a", column = "b")]
    id: i64,
}

fn main() {}
