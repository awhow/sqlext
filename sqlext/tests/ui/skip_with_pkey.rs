#[derive(sqlext::ToRow)]
struct Row {
    #[sqlext(skip, pkey)]
    id: i64,
}

fn main() {}
