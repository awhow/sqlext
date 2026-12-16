//! Compile-fail tests: each file in `tests/ui` must fail with the error in
//! its `.stderr` file. Regenerate with `TRYBUILD=overwrite cargo test --test ui`.

#[test]
fn ui() {
    trybuild::TestCases::new().compile_fail("tests/ui/*.rs");
}
