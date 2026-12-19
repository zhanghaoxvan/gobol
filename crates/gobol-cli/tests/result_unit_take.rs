mod common;

use common::run_inline_test;

#[test]
fn result_take_with_unit_payload_returns_void() {
    let result = run_inline_test(
        r#"func close_result(): Result<(), str> {
    Result::Err("not connected")
}

func main() {
    if false {
        close_result().take();
    }
    io::println("continued");
}"#,
    );

    result.assert_success();
    assert_eq!(result.stdout.trim(), "continued");
}
