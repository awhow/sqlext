#[derive(sqlext::ToRow)]
struct Row {
    #[sqlext(primary)]
    id: i64,
}

fn main() {}
