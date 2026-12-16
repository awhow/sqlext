#[derive(sqlext::ToRow)]
#[sqlext(schema = "public")]
struct Row {
    id: i64,
}

fn main() {}
