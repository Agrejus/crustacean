use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn examples_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn run_crustc(args: &[&str]) -> (String, String, bool) {
    let output = Command::new(env!("CARGO_BIN_EXE_crustc"))
        .args(args)
        .output()
        .expect("failed to run crustc");

    (
        String::from_utf8(output.stdout).expect("stdout was not utf-8"),
        String::from_utf8(output.stderr).expect("stderr was not utf-8"),
        output.status.success(),
    )
}

fn write_temp_source(name: &str, contents: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time went backwards")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("crustacean-{name}-{unique}.crs"));
    fs::write(&path, contents).expect("failed to write temp source");
    path
}

#[test]
fn parse_hello_snapshot_contains_function_shape() {
    let example = examples_path("hello.crs");
    let (stdout, stderr, success) = run_crustc(&["parse", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("module: Some("));
    assert!(stdout.contains("name: \"greet\""));
    assert!(stdout.contains("return_type: TypeExpr {"));
    assert!(stdout.contains("kind: Primitive("));
    assert!(stdout.contains("Binary {"));
}

#[test]
fn lower_safe_divide_snapshot_contains_result_types() {
    let example = examples_path("safe_divide.crs");
    let (stdout, stderr, success) = run_crustc(&["lower", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(!stdout.contains("CrustResult"));
    assert!(stdout.contains("Result("));
    assert!(stdout.contains("kind: Error("));
    assert!(stdout.contains("kind: Ok("));
}

#[test]
fn emit_status_snapshot_matches_enum_value_output() {
    let example = examples_path("status.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-ts", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    let expected = r#"// module examples.status

export type orderStatus = "pending" | "paid" | "cancelled";

export function normalizeStatus(wasPaid: boolean): orderStatus {
    if (wasPaid) {
        return "paid";
    }
    return "pending";
}
"#;
    assert_eq!(stdout, expected);
}

#[test]
fn emit_collections_snapshot_contains_list_map_and_indexing() {
    let example = examples_path("collections.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-ts", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("function crustGetList<T>(value: Array<T>, index: number): T {"));
    assert!(stdout.contains("function crustGetMap<K, V>(value: Map<K, V>, key: K): V {"));
    assert!(stdout.contains("const numbers = [1, 2, 3];"));
    assert!(stdout.contains("const scores = new Map([[\"ada\", 10], [\"grace\", 9]]);"));
    assert!(stdout.contains("return crustGetList(numbers, 1);"));
    assert!(stdout.contains("return crustGetMap(scores, name);"));
}

#[test]
fn emit_v0_2_snapshot_contains_alias_resolution_and_safe_helpers() {
    let example = examples_path("v0_2.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-ts", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("function crustGetMapOptional<K, V>(value: Map<K, V>, key: K): CrustOption<V> {"));
    assert!(stdout.contains("function displayScore(scores: Map<string, number>, name: string): number {"));
    assert!(stdout.contains("const maybeScore = crustGetMapOptional(scores, name);"));
    assert!(stdout.contains("return (maybeScore.kind === \"some\" ? maybeScore.value : 0);"));
}

#[test]
fn emit_v0_3_snapshot_contains_generics_and_match_output() {
    let example = examples_path("v0_3.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-ts", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("function first<T>(items: Array<T>): CrustOption<T> {"));
    assert!(stdout.contains("type authResult = { kind: \"success\"; value: number } | { kind: \"invalidPassword\" } | { kind: \"lockedOut\"; value: string };"));
    assert!(stdout.contains("if (auth.kind === \"success\") {"));
    assert!(stdout.contains("const userId = auth.value;"));
}

#[test]
fn emit_js_v0_3_snapshot_contains_tagged_enum_and_match_output() {
    let example = examples_path("v0_3.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-js", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("/** @typedef {{ kind: \"success\", value: number }|{ kind: \"invalidPassword\" }|{ kind: \"lockedOut\", value: string }} authResult */"));
    assert!(stdout.contains("/** @template T */"));
    assert!(stdout.contains("if (auth.kind === \"success\") {"));
    assert!(stdout.contains("const userId = auth.value;"));
}

#[test]
fn emit_py_v0_3_snapshot_contains_tagged_enum_and_match_output() {
    let example = examples_path("v0_3.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-py", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("# tagged enum authResult"));
    assert!(stdout.contains("def first(items):"));
    assert!(stdout.contains("if auth[\"kind\"] == \"success\":"));
    assert!(stdout.contains("userId = auth[\"value\"]"));
}

#[test]
fn emit_go_v0_3_snapshot_contains_tagged_struct_and_match_output() {
    let example = examples_path("v0_3.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-go", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("type authResult struct {"));
    assert!(stdout.contains("Success int"));
    assert!(stdout.contains("func first[T any](items []T) CrustOption[T] {"));
    assert!(stdout.contains("if auth.Kind == \"success\" {"));
    assert!(stdout.contains("userId := auth.Success"));
}

#[test]
fn emit_cs_v0_3_snapshot_contains_tagged_record_and_match_output() {
    let example = examples_path("v0_3.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-cs", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("public sealed record AuthResult(string Kind, int Success = default!, string LockedOut = default!)"));
    assert!(stdout.contains("public static AuthResult FromSuccess(int value) => new(\"success\", Success: value);"));
    assert!(stdout.contains("public static CrustOption<T> First<T>(List<T> Items)"));
    assert!(stdout.contains("if (Auth.Kind == \"success\")"));
    assert!(stdout.contains("var UserId = Auth.Success;"));
}

#[test]
fn emit_java_v0_3_snapshot_contains_tagged_record_and_match_output() {
    let example = examples_path("v0_3.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-java", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("public record AuthResult(String kind, Integer success, String lockedOut) {"));
    assert!(stdout.contains("public static AuthResult fromSuccess(Integer value) {"));
    assert!(stdout.contains("public static <T> CrustOption<T> first(ArrayList<T> items) {"));
    assert!(stdout.contains("if (auth.kind().equals(\"success\")) {"));
    assert!(stdout.contains("var userId = auth.success();"));
}

#[test]
fn emit_js_status_snapshot_matches_dynamic_backend_shape() {
    let example = examples_path("status.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-js", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    let expected = r#"// module examples.status

export const orderStatus = Object.freeze({
    pending: "pending",
    paid: "paid",
    cancelled: "cancelled",
});

export function normalizeStatus(wasPaid) {
    if (wasPaid) {
        return "paid";
    }
    return "pending";
}
"#;
    assert_eq!(stdout, expected);
}

#[test]
fn emit_js_collections_snapshot_contains_runtime_helpers() {
    let example = examples_path("collections.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-js", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("function crustGetList(value, index) {"));
    assert!(stdout.contains("function crustGetMap(value, key) {"));
    assert!(stdout.contains("const numbers = [1, 2, 3];"));
    assert!(stdout.contains("return crustGetList(numbers, 1);"));
    assert!(stdout.contains("return crustGetMap(scores, name);"));
}

#[test]
fn emit_py_status_snapshot_matches_python_backend_shape() {
    let example = examples_path("status.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-py", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    let expected = r#"# module examples.status

from enum import Enum

class orderStatus(Enum):
    pending = "pending"
    paid = "paid"
    cancelled = "cancelled"

def normalizeStatus(wasPaid):
    if wasPaid:
        return orderStatus.paid
    return orderStatus.pending
"#;
    assert_eq!(stdout, expected);
}

#[test]
fn emit_py_collections_snapshot_contains_runtime_helpers() {
    let example = examples_path("collections.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-py", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("def crust_get_list(value, index):"));
    assert!(stdout.contains("def crust_get_map(value, key):"));
    assert!(stdout.contains("numbers = [1, 2, 3]"));
    assert!(stdout.contains("return crust_get_list(numbers, 1)"));
    assert!(stdout.contains("return crust_get_map(scores, name)"));
}

#[test]
fn emit_cs_status_snapshot_matches_csharp_backend_shape() {
    let example = examples_path("status.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-cs", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    let expected = r#"using System;
using System.Collections.Generic;

namespace Examples.Status;

public enum OrderStatus 
{
    Pending,
    Paid,
    Cancelled,
}

public static class ModuleFunctions
{
    public static OrderStatus NormalizeStatus(bool WasPaid)
    {
        if (WasPaid)
        {
            return OrderStatus.Paid;
        }
        return OrderStatus.Pending;
    }

}
"#;
    assert_eq!(stdout, expected);
}

#[test]
fn emit_cs_collections_snapshot_contains_runtime_helpers() {
    let example = examples_path("collections.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-cs", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("public static T CrustGetList<T>(IReadOnlyList<T> value, int index)"));
    assert!(stdout.contains("public static V CrustGetMap<K, V>(IReadOnlyDictionary<K, V> value, K key)"));
    assert!(stdout.contains("var Numbers = new List<int> { 1, 2, 3 };"));
    assert!(stdout.contains("return CrustRuntime.CrustGetList(Numbers, 1);"));
    assert!(stdout.contains("return CrustRuntime.CrustGetMap(Scores, Name);"));
}

#[test]
fn emit_java_status_snapshot_matches_java_backend_shape() {
    let example = examples_path("status.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-java", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    let expected = r#"import java.util.*;

package examples.status;

public final class CrustModule {
    public enum OrderStatus { PENDING, PAID, CANCELLED }

    public static OrderStatus normalizeStatus(Boolean wasPaid) {
        if (wasPaid) {
            return OrderStatus.PAID;
        }
        return OrderStatus.PENDING;
    }

}
"#;
    assert_eq!(stdout, expected);
}

#[test]
fn emit_java_collections_snapshot_contains_runtime_helpers() {
    let example = examples_path("collections.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-java", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("private static <T> T crustGetList(List<T> value, int index)"));
    assert!(stdout.contains("private static <K, V> V crustGetMap(Map<K, V> value, K key)"));
    assert!(stdout.contains("var numbers = new ArrayList<Integer>(List.of(1, 2, 3));"));
    assert!(stdout.contains("return CrustRuntime.crustGetList(numbers, 1);"));
    assert!(stdout.contains("return CrustRuntime.crustGetMap(scores, name);"));
}

#[test]
fn fmt_collections_snapshot_is_canonical() {
    let example = examples_path("collections.crs");
    let (stdout, stderr, success) = run_crustc(&["fmt", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    let expected = r#"module examples.collections

export define function lookupScore
    given name as text
    return integer
begin
    let numbers as list of integer = [1, 2, 3]
    let scores as map of text to integer = {
    "ada": 10,
    "grace": 9
}
    if (name == "numbers") then
        return numbers[1]
    end
    return scores[name]
end
"#;
    assert_eq!(stdout, expected);
}

#[test]
fn fmt_write_rewrites_source_in_place() {
    let source = write_temp_source(
        "fmt-write",
        r#"
module examples.collections

export define function lookupScore
given name as text
return integer
begin
let numbers as list of integer = [1,2,3]
return numbers[1]
end
"#,
    );

    let (stdout, stderr, success) = run_crustc(&["fmt", source.to_str().unwrap(), "--write"]);
    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.is_empty());

    let rewritten = fs::read_to_string(&source).expect("failed to read rewritten source");
    assert!(rewritten.contains("    given name as text"));
    assert!(rewritten.contains("    let numbers as list of integer = [1, 2, 3]"));
}

#[test]
fn fmt_check_passes_for_canonical_source() {
    let source = write_temp_source(
        "fmt-check-pass",
        r#"module examples.collections

export define function lookupScore
    given name as text
    return integer
begin
    let numbers as list of integer = [1, 2, 3]
    let scores as map of text to integer = {
    "ada": 10,
    "grace": 9
}
    if (name == "numbers") then
        return numbers[1]
    end
    return scores[name]
end
"#,
    );
    let (stdout, stderr, success) = run_crustc(&["fmt", source.to_str().unwrap(), "--check"]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("is already formatted"));
}

#[test]
fn fmt_check_fails_for_non_canonical_source() {
    let source = write_temp_source(
        "fmt-check",
        r#"
module examples.collections

export define function lookupScore
given name as text
return integer
begin
let numbers as list of integer = [1,2,3]
return numbers[1]
end
"#,
    );

    let (stdout, stderr, success) = run_crustc(&["fmt", source.to_str().unwrap(), "--check"]);
    assert!(!success);
    assert!(stdout.is_empty());
    assert!(stderr.contains("format check failed"));

    let unchanged = fs::read_to_string(&source).expect("failed to read original source");
    assert!(unchanged.contains("given name as text"));
    assert!(unchanged.contains("[1,2,3]"));
}

#[test]
fn emit_go_snapshot_contains_runtime_helpers() {
    let example = examples_path("collections.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-go", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("package collections"));
    assert!(stdout.contains("func crustGetList[T any](value []T, index int) T {"));
    assert!(stdout.contains("func crustGetMap[K comparable, V any](value map[K]V, key K) V {"));
    assert!(stdout.contains("func LookupScore(name string) int {"));
    assert!(stdout.contains("return crustGetList(numbers, 1)"));
    assert!(stdout.contains("return crustGetMap(scores, name)"));
}

#[test]
fn check_reports_missing_return_diagnostic() {
    let source = write_temp_source(
        "missing-return",
        r#"
module examples.bad

define function classify
    given value as integer
    return text
begin
    if value > 0 then
        return "positive"
    end
end
"#,
    );

    let (_stdout, stderr, success) = run_crustc(&["check", source.to_str().unwrap()]);
    assert!(!success);
    assert!(stderr.contains(
        "line 4, column 17 to line 11, column 4: not all code paths return a value in function `classify`"
    ));
}

#[test]
fn parse_reports_line_and_column_for_syntax_error() {
    let source = write_temp_source(
        "syntax-error",
        r#"
module examples.bad

define function broken
    given value as integer
    return integer
begin
    return +
end
"#,
    );

    let (_stdout, stderr, success) = run_crustc(&["parse", source.to_str().unwrap()]);
    assert!(!success);
    assert!(stderr.contains("line 8, columns 12-13: expected expression"));
}
