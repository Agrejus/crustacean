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

fn write_temp_project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time went backwards")
        .as_nanos();
    let root = std::env::temp_dir().join(format!("crustacean-project-{name}-{unique}"));
    fs::create_dir_all(&root).expect("failed to create temp project root");

    for (relative_path, contents) in files {
        let path = root.join(relative_path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("failed to create temp project parent");
        }
        fs::write(&path, contents).expect("failed to write temp project file");
    }

    root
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
    assert!(stdout.contains("numbers[1] = 99;"));
    assert!(stdout.contains("scores.set(\"ada\", 11);"));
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
fn emit_ts_function_type_snapshot_contains_callback_shape() {
    let path = write_temp_source(
        "function-types-ts",
        r#"
module examples.function_values

function add
    visibility public
    parameter left as integer
    parameter right as integer
    returns integer
begin
    return left + right
end

function apply
    visibility public
    parameter op as function taking integer and integer returning integer
    returns integer
begin
    return call op with 1, 2
end
"#,
    );
    let (stdout, stderr, success) = run_crustc(&["emit-ts", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("export function add(left: number, right: number): number {"));
    assert!(stdout.contains("export function apply(op: (arg0: number, arg1: number) => number): number {"));
    assert!(stdout.contains("return op(1, 2);"));
}

#[test]
fn emit_ts_lambda_snapshot_contains_inline_lambda_shape() {
    let path = write_temp_source(
        "lambda-ts",
        r#"
module examples.lambda_values

function makeAdder
    visibility public
    parameter amount as integer
    returns function taking integer returning integer
begin
    return function
        parameter value as integer
        returns integer
    begin
        value + amount
    end
end
"#,
    );
    let (stdout, stderr, success) = run_crustc(&["emit-ts", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("export function makeAdder(amount: number): (arg0: number) => number {"));
    assert!(stdout.contains("return ((value: number) : number => (value + amount));"));
}

#[test]
fn emit_ts_literal_match_snapshot_contains_wildcard_fallback() {
    let path = write_temp_source(
        "match-literals-ts",
        r#"
module examples.match_literals

function classify
    visibility public
    parameter flag as boolean
    returns text
begin
    match flag
        when true then
            return "yes"
        when any then
            return "no"
    end
end
"#,
    );
    let (stdout, stderr, success) = run_crustc(&["emit-ts", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("if (flag === true) {"));
    assert!(stdout.contains("return \"yes\";"));
    assert!(stdout.contains("else if (true) {"));
    assert!(stdout.contains("return \"no\";"));
}

#[test]
fn emit_ts_pair_snapshot_contains_tuple_lowering() {
    let path = write_temp_source(
        "pair-ts",
        r#"
module examples.pairs

function buildPair
    visibility public
    returns pair of integer and text
begin
    return pair
    begin
        first 1
        second "ada"
    end
end

function describe
    visibility public
    returns text
begin
    let info as pair of integer and text = call buildPair
    return info.second
end
"#,
    );
    let (stdout, stderr, success) = run_crustc(&["emit-ts", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("export function buildPair(): [number, string] {"));
    assert!(stdout.contains("return [1, \"ada\"];"));
    assert!(stdout.contains("const info = buildPair();"));
    assert!(stdout.contains("return info[1];"));
}

#[test]
fn emit_ts_stdlib_snapshot_contains_text_numeric_and_list_helpers() {
    let path = write_temp_source(
        "stdlib-ts",
        r#"
module examples.stdlib

function summarize
    visibility public
    returns text
begin
    let clean as text = call trim with " Ada "
    let loud as text = call uppercase with clean
    let quiet as text = call lowercase with loud
    let pieces as list of text = call split with "Ada,Lovelace", ","
    let normalized as text = call replaceAll with quiet, "ada", "grace"
    let hasSuffix as boolean = call endsWith with clean, "a"
    let values as list of integer = list
    begin
        value -1
        value 2
        value 4
    end
    let positive as list of integer = call filter with values, function
        parameter value as integer
        returns boolean
    begin
        value > 0
    end
    let texts as list of text = call transform with positive, function
        parameter value as integer
        returns text
    begin
        call toText with value
    end
    let finalTexts as list of text = call append with texts, normalized
    let joined as text = call join with finalTexts, ","
    let best as integer = call maximum with (call absolute with -4), (call minimum with 3, 5)
    if hasSuffix then
        let outputParts as list of text = call append with pieces, joined
        return call join with outputParts, "|"
    else
        return call toText with best
    end
end
"#,
    );
    let (stdout, stderr, success) = run_crustc(&["emit-ts", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("const clean = \" Ada \".trim();"));
    assert!(stdout.contains("const loud = clean.toUpperCase();"));
    assert!(stdout.contains("const quiet = loud.toLowerCase();"));
    assert!(stdout.contains("const pieces = \"Ada,Lovelace\".split(\",\");"));
    assert!(stdout.contains("const normalized = quiet.split(\"ada\").join(\"grace\");"));
    assert!(stdout.contains("const hasSuffix = clean.endsWith(\"a\");"));
    assert!(stdout.contains("const positive = values.filter("));
    assert!(stdout.contains("const texts = positive.map("));
    assert!(stdout.contains("const finalTexts = [...texts, normalized];"));
    assert!(stdout.contains("const joined = finalTexts.join(\",\");"));
    assert!(stdout.contains("const best = Math.max(Math.abs(-4), Math.min(3, 5));"));
    assert!(stdout.contains("const outputParts = [...pieces, joined];"));
    assert!(stdout.contains("return outputParts.join(\"|\");"));
}

#[test]
fn emit_ts_time_snapshot_contains_unix_time_helpers() {
    let example = examples_path("time.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-ts", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("return Math.floor(Date.now() / 1000);"));
    assert!(stdout.contains("return Date.now();"));
}

#[test]
fn emit_py_time_snapshot_contains_time_import_and_helpers() {
    let example = examples_path("time.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-py", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("import time"));
    assert!(stdout.contains("return int(time.time())"));
    assert!(stdout.contains("return int(time.time() * 1000)"));
}

#[test]
fn emit_ts_json_snapshot_contains_sorted_map_encoding() {
    let example = examples_path("json.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-ts", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("Array.from(payload.entries()).sort((left, right) => left[0].localeCompare(right[0]))"));
    assert!(stdout.contains("return (\"{\" + Array.from(payload.entries())"));
}

#[test]
fn emit_py_json_snapshot_contains_json_module_usage() {
    let example = examples_path("json.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-py", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("import json"));
    assert!(stdout.contains("return json.dumps(payload, sort_keys=True, separators=(\",\", \":\"))"));
}

#[test]
fn emit_go_json_snapshot_contains_json_helper() {
    let example = examples_path("json.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-go", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("\"encoding/json\""));
    assert!(stdout.contains("func crustToJson[T any](value T) string {"));
    assert!(stdout.contains("return crustToJson(payload)"));
}

#[test]
fn emit_py_http_snapshot_contains_http_helper() {
    let example = examples_path("http.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-py", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("import urllib.request"));
    assert!(stdout.contains("def crust_send_http(client, request):"));
    assert!(stdout.contains("return crust_send_http(client, request)"));
}

#[test]
fn emit_go_http_snapshot_contains_http_helper() {
    let example = examples_path("http.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-go", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("\"net/http\""));
    assert!(stdout.contains("func crustSendHttp(client HttpClient, request HttpRequest) CrustResult[HttpResponse, string] {"));
    assert!(stdout.contains("return crustSendHttp(client, request)"));
}

#[test]
fn emit_cs_http_snapshot_contains_http_helper() {
    let example = examples_path("http.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-cs", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("using System.Net.Http;"));
    assert!(stdout.contains("file static class CrustHttp"));
    assert!(stdout.contains("return CrustHttp.CrustSendHttp(Client, Request);"));
}

#[test]
fn emit_java_http_snapshot_contains_http_helper() {
    let example = examples_path("http.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-java", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("private static CrustResult<HttpResponse, String> crustSendHttp(HttpClient client, HttpRequest request) {"));
    assert!(stdout.contains("return crustSendHttp(client, request);"));
}

#[test]
fn emit_ts_file_snapshot_contains_fs_helper() {
    let example = examples_path("files.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-ts", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("import * as fs from \"node:fs\";"));
    assert!(stdout.contains("function crustReadTextFile(fileSystem: fileSystem, filePath: string): CrustResult<string, string> {"));
    assert!(stdout.contains("return crustReadTextFile(files, \"config.txt\");"));
}

#[test]
fn emit_js_file_snapshot_contains_fs_helper() {
    let example = examples_path("files.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-js", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("const fs = require(\"node:fs\");"));
    assert!(stdout.contains("function crustReadTextFile(fileSystem, filePath) {"));
    assert!(stdout.contains("return crustReadTextFile(files, \"config.txt\");"));
}

#[test]
fn emit_py_file_snapshot_contains_file_helper() {
    let example = examples_path("files.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-py", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("import os"));
    assert!(stdout.contains("def crust_read_text_file(file_system, file_path):"));
    assert!(stdout.contains("return crust_read_text_file(files, \"config.txt\")"));
}

#[test]
fn emit_go_file_snapshot_contains_file_helper() {
    let example = examples_path("files.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-go", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("\"os\""));
    assert!(stdout.contains("\"path/filepath\""));
    assert!(stdout.contains("func crustReadTextFile(fileSystem FileSystem, filePath string) CrustResult[string, string] {"));
}

#[test]
fn emit_cs_file_snapshot_contains_file_helper() {
    let example = examples_path("files.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-cs", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("using System.IO;"));
    assert!(stdout.contains("file static class CrustFile"));
    assert!(stdout.contains("return CrustFile.CrustReadTextFile(Files, \"config.txt\");"));
}

#[test]
fn emit_java_file_snapshot_contains_file_helper() {
    let example = examples_path("files.crs");
    let (stdout, stderr, success) = run_crustc(&["emit-java", example.to_str().unwrap()]);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("private static CrustResult<String, String> crustReadTextFile(FileSystem fileSystem, String filePath) {"));
    assert!(stdout.contains("return crustReadTextFile(files, \"config.txt\");"));
}

#[test]
fn emit_ts_http_rejects_capability_calls() {
    let example = examples_path("http.crs");
    let (_stdout, stderr, success) = run_crustc(&["emit-ts", example.to_str().unwrap()]);

    assert!(!success);
    assert!(stderr.contains("backend `ts` does not yet support HTTP capability calls"));
}

#[test]
fn emit_js_http_rejects_capability_calls() {
    let example = examples_path("http.crs");
    let (_stdout, stderr, success) = run_crustc(&["emit-js", example.to_str().unwrap()]);

    assert!(!success);
    assert!(stderr.contains("backend `js` does not yet support HTTP capability calls"));
}

#[test]
fn check_reports_pure_effect_diagnostic() {
    let path = write_temp_source(
        "pure-effects-check",
        r#"
module examples.effects

function readFirst
    visibility public
    effects pure
    parameter items as list of integer
    returns integer
begin
    return value in items at index 0
end
"#,
    );
    let (stdout, stderr, success) = run_crustc(&["check", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(!success, "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stderr.contains("direct indexing is not allowed inside functions declared with `effects pure`; use `get(...)` instead"));
}

#[test]
fn check_reports_time_effect_diagnostic() {
    let path = write_temp_source(
        "pure-time-check",
        r#"
module examples.effects

function issuedAt
    visibility public
    effects pure
    returns integer
begin
    return call currentUnixSeconds
end
"#,
    );
    let (stdout, stderr, success) = run_crustc(&["check", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(!success, "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stderr.contains("`currentUnixSeconds` is not allowed inside functions declared with `effects pure`"));
}

#[test]
fn check_reports_json_helper_type_diagnostic() {
    let path = write_temp_source(
        "json-check",
        r#"
module examples.json.invalid

function serialize
    visibility public
    parameter value as map of integer to text
    returns text
begin
    return call toJson with value
end
"#,
    );
    let (stdout, stderr, success) = run_crustc(&["check", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(!success, "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stderr.contains("`toJson` requires a JSON-compatible value"));
}

#[test]
fn check_reports_file_helper_type_diagnostic() {
    let path = write_temp_source(
        "file-check",
        r#"
module examples.files.invalid

function readConfig
    visibility public
    parameter files as text
    returns result of text or text
begin
    return call readTextFile with files, 1
end
"#,
    );
    let (stdout, stderr, success) = run_crustc(&["check", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(!success, "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stderr.contains("`readTextFile` requires `fileSystem` as the first argument"));
    assert!(stderr.contains("`readTextFile` requires `text` path as the second argument"));
}

#[test]
fn check_async_controlled_english_source_succeeds() {
    let path = write_temp_source(
        "async-check",
        r#"
module examples.async.lookup

function fetchScore
    visibility public
    runs asynchronously
    parameter name as text
    returns integer
begin
    return 10
end

function lookupScore
    visibility public
    runs asynchronously
    parameter name as text
    returns integer
begin
    let pendingScore as task of integer = call fetchScore with name asynchronously
    let score as integer = wait for pendingScore
    return score
end
"#,
    );
    let (stdout, stderr, success) = run_crustc(&["check", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("ok: module="));
}

#[test]
fn emit_ts_async_snapshot_contains_native_async_lowering() {
    let path = write_temp_source(
        "async-emit-ts",
        r#"
module examples.async.lookup

function fetchScore
    visibility public
    runs asynchronously
    parameter name as text
    returns integer
begin
    return 10
end

function lookupScore
    visibility public
    runs asynchronously
    parameter name as text
    returns integer
begin
    return wait for call fetchScore with name
end
"#,
    );
    let (stdout, stderr, success) = run_crustc(&["emit-ts", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("export") || stdout.contains("async function fetchScore(name: string): Promise<number> {") || stdout.contains("async function fetchScore(name: string): Promise<number>"));
    assert!(stdout.contains("async function fetchScore(name: string): Promise<number> {"));
    assert!(stdout.contains("async function lookupScore(name: string): Promise<number> {"));
    assert!(stdout.contains("return await fetchScore(name);"));
}

#[test]
fn emit_js_async_snapshot_contains_native_async_lowering() {
    let path = write_temp_source(
        "async-emit-js",
        r#"
module examples.async.lookup

function fetchScore
    visibility public
    runs asynchronously
    parameter name as text
    returns integer
begin
    return 10
end

function lookupScore
    visibility public
    runs asynchronously
    parameter name as text
    returns integer
begin
    return wait for call fetchScore with name
end
"#,
    );
    let (stdout, stderr, success) = run_crustc(&["emit-js", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("async function fetchScore(name) {"));
    assert!(stdout.contains("async function lookupScore(name) {"));
    assert!(stdout.contains("return await fetchScore(name);"));
}

#[test]
fn emit_py_async_snapshot_contains_native_async_lowering() {
    let path = write_temp_source(
        "async-emit-py",
        r#"
module examples.async.lookup

function fetchScore
    visibility public
    runs asynchronously
    parameter name as text
    returns integer
begin
    return 10
end

function lookupScore
    visibility public
    runs asynchronously
    parameter name as text
    returns integer
begin
    return wait for call fetchScore with name
end
"#,
    );
    let (stdout, stderr, success) = run_crustc(&["emit-py", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("async def fetchScore(name):"));
    assert!(stdout.contains("async def lookupScore(name):"));
    assert!(stdout.contains("return await fetchScore(name)"));
}

#[test]
fn emit_cs_async_snapshot_contains_native_async_lowering() {
    let path = write_temp_source(
        "async-emit-cs",
        r#"
module examples.async.lookup

function fetchScore
    visibility public
    runs asynchronously
    parameter name as text
    returns integer
begin
    return 10
end

function lookupScore
    visibility public
    runs asynchronously
    parameter name as text
    returns integer
begin
    return wait for call fetchScore with name
end
"#,
    );
    let (stdout, stderr, success) = run_crustc(&["emit-cs", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("using System.Threading.Tasks;"));
    assert!(stdout.contains("public static async Task<int> FetchScore(string Name)"));
    assert!(stdout.contains("public static async Task<int> LookupScore(string Name)"));
    assert!(stdout.contains("return await FetchScore(Name);"));
}

#[test]
fn emit_go_still_rejects_async_modules() {
    let path = write_temp_source(
        "async-emit-go",
        r#"
module examples.async.lookup

function fetchScore
    visibility public
    runs asynchronously
    parameter name as text
    returns integer
begin
    return 10
end
"#,
    );
    let (_stdout, stderr, success) = run_crustc(&["emit-go", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);

    assert!(!success);
    assert!(stderr.contains("backend `go` does not yet support async functions or task-based execution"));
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

function lookupScore
    visibility public
    parameter name as text
    returns integer
begin
    let numbers as list of integer = list
    begin
        value 1
        value 2
        value 3
    end
    let scores as map of text to integer = map
    begin
        key "ada" value 10
        key "grace" value 9
    end
    set value in numbers at index 1 to 99
    set value in scores for key "ada" to 11
    if (name == "numbers") then
        return value in numbers at index 1
    end
    return value in scores for key name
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

function lookupScore
    visibility public
parameter name as text
returns integer
begin
let numbers as list of integer = list
begin
    value 1
    value 2
    value 3
end
return value in numbers at index 1
end
"#,
    );

    let (stdout, stderr, success) = run_crustc(&["fmt", source.to_str().unwrap(), "--write"]);
    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.is_empty());

    let rewritten = fs::read_to_string(&source).expect("failed to read rewritten source");
    assert!(rewritten.contains("    parameter name as text"));
    assert!(rewritten.contains("    let numbers as list of integer = list
    begin
        value 1
        value 2
        value 3
    end"));
}

#[test]
fn fmt_check_passes_for_canonical_source() {
    let source = write_temp_source(
        "fmt-check-pass",
        r#"module examples.collections

function lookupScore
    visibility public
    parameter name as text
    returns integer
begin
    let numbers as list of integer = list
    begin
        value 1
        value 2
        value 3
    end
    let scores as map of text to integer = map
    begin
        key "ada" value 10
        key "grace" value 9
    end
    if (name == "numbers") then
        return value in numbers at index 1
    end
    return value in scores for key name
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

function lookupScore
    visibility public
parameter name as text
returns integer
begin
let numbers as list of integer = list
begin
    value 1
    value 2
    value 3
end
return value in numbers at index 1
end
"#,
    );

    let (stdout, stderr, success) = run_crustc(&["fmt", source.to_str().unwrap(), "--check"]);
    assert!(!success);
    assert!(stdout.is_empty());
    assert!(stderr.contains("format check failed"));

    let unchanged = fs::read_to_string(&source).expect("failed to read original source");
    assert!(unchanged.contains("parameter name as text"));
    assert!(unchanged.contains("let numbers as list of integer = list"));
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
    assert!(stdout.contains("numbers[1] = 99"));
    assert!(stdout.contains("scores[\"ada\"] = 11"));
    assert!(stdout.contains("return crustGetList(numbers, 1)"));
    assert!(stdout.contains("return crustGetMap(scores, name)"));
}

#[test]
fn check_reports_missing_return_diagnostic() {
    let source = write_temp_source(
        "missing-return",
        r#"
module examples.bad

function classify
    visibility private
    parameter value as integer
    returns text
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
        "line 4, column 10 to line 12, column 4: not all code paths return a value in function `classify`"
    ));
}

#[test]
fn parse_reports_line_and_column_for_syntax_error() {
    let source = write_temp_source(
        "syntax-error",
        r#"
module examples.bad

function broken
    visibility private
    parameter value as integer
    returns integer
begin
    return +
end
"#,
    );

    let (_stdout, stderr, success) = run_crustc(&["parse", source.to_str().unwrap()]);
    assert!(!success);
    assert!(stderr.contains("line 9, columns 12-13: expected expression"));
}

#[test]
fn build_manifest_emits_ts_output_and_package_json() {
    let project = write_temp_project(
        "manifest-ts",
        &[
            (
                "src/main.crs",
                r#"
module examples.manifest_build

function greet
    visibility public
    returns text
begin
    return "hello"
end
"#,
            ),
            (
                "crustacean.toml",
                r#"
[project]
name = "manifest-demo"
version = "0.3.0"
entry = "src/main.crs"
source_roots = ["src"]

[build]
target = "ts"
out_dir = "dist"

[packages.lodash]
kind = "portable-alias"

[targets.ts]
out_file = "bundle.ts"

[targets.ts.packages.lodash]
package = "lodash"
version = "^4"

[interop.lodash]
mode = "module"
"#,
            ),
        ],
    );
    let manifest = project.join("crustacean.toml");
    let output_path = project.join("dist/bundle.ts");
    let package_json_path = project.join("dist/package.json");

    let (stdout, stderr, success) = run_crustc(&["build", manifest.to_str().unwrap()]);
    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("built target=ts project=manifest-demo"));

    let emitted = fs::read_to_string(&output_path).expect("expected emitted TypeScript file");
    assert!(emitted.contains("export function greet(): string {"));

    let package_json =
        fs::read_to_string(&package_json_path).expect("expected generated package.json");
    assert!(package_json.contains(r#""name": "manifest-demo""#));
    assert!(package_json.contains(r#""version": "0.3.0""#));
    assert!(package_json.contains(r#""lodash": "^4""#));

    let _ = fs::remove_dir_all(project);
}

#[test]
fn build_manifest_rejects_missing_selected_target_package_mapping() {
    let project = write_temp_project(
        "manifest-missing-package-map",
        &[
            (
                "src/main.crs",
                r#"
module examples.manifest_build

function greet
    visibility public
    returns text
begin
    return "hello"
end
"#,
            ),
            (
                "crustacean.toml",
                r#"
[project]
name = "manifest-demo"
entry = "src/main.crs"

[build]
target = "ts"
out_dir = "dist"

[packages.lodash]
kind = "portable-alias"
"#,
            ),
        ],
    );
    let manifest = project.join("crustacean.toml");

    let (_stdout, stderr, success) = run_crustc(&["build", manifest.to_str().unwrap()]);
    assert!(!success);
    assert!(stderr.contains(
        "build.target `ts` must define a [targets.ts] section when packages are declared"
    ));

    let _ = fs::remove_dir_all(project);
}

#[test]
fn build_manifest_rejects_disallowed_capability_usage() {
    let project = write_temp_project(
        "manifest-capabilities",
        &[
            (
                "src/main.crs",
                r#"
module examples.manifest_capabilities

function stamp
    visibility public
    returns integer
begin
    return call currentUnixSeconds
end
"#,
            ),
            (
                "crustacean.toml",
                r#"
[project]
name = "manifest-capabilities"
entry = "src/main.crs"

[build]
target = "py"
out_dir = "dist"

[capabilities]
allow = ["file"]
"#,
            ),
        ],
    );
    let manifest = project.join("crustacean.toml");

    let (_stdout, stderr, success) = run_crustc(&["build", manifest.to_str().unwrap()]);
    assert!(!success);
    assert!(stderr.contains("does not allow required capabilities: time"));

    let _ = fs::remove_dir_all(project);
}

#[test]
fn build_manifest_emits_ts_external_binding_wrapper() {
    let project = write_temp_project(
        "manifest-external-ts",
        &[
            (
                "src/main.crs",
                r#"
module examples.external_lodash

function chunkText
    visibility public
    external binding lodash.chunk
    parameter items as list of text
    parameter size as integer
    returns list of list of text
end

function firstChunk
    visibility public
    parameter items as list of text
    returns list of text
begin
    let chunks as list of list of text = call chunkText with items, 2
    return value in chunks at index 0
end
"#,
            ),
            (
                "crustacean.toml",
                r#"
[project]
name = "external-demo"
entry = "src/main.crs"
source_roots = ["src"]

[build]
target = "ts"
out_dir = "dist"

[packages.lodash]
kind = "portable-alias"

[targets.ts]
out_file = "external.ts"

[targets.ts.packages.lodash]
package = "lodash"
version = "^4"

[interop.lodash]
mode = "namespace"
symbol = "_"
"#,
            ),
        ],
    );
    let manifest = project.join("crustacean.toml");
    let output_path = project.join("dist/external.ts");

    let (stdout, stderr, success) = run_crustc(&["build", manifest.to_str().unwrap()]);
    assert!(success, "stderr:\n{stderr}");
    assert!(stdout.contains("built target=ts project=external-demo"));

    let emitted = fs::read_to_string(&output_path).expect("expected emitted TypeScript file");
    assert!(emitted.contains("import * as _ from \"lodash\";"));
    assert!(emitted.contains("export function chunkText(items: Array<string>, size: number): Array<Array<string>> {"));
    assert!(emitted.contains("return _.chunk(items, size);"));
    assert!(emitted.contains("const chunks = chunkText(items, 2);"));

    let _ = fs::remove_dir_all(project);
}

#[test]
fn emit_ts_rejects_external_binding_without_manifest() {
    let source = write_temp_source(
        "external-binding-direct-emit",
        r#"
module examples.external_lodash

function chunkText
    visibility public
    external binding lodash.chunk
    parameter items as list of text
    parameter size as integer
    returns list of list of text
end
"#,
    );

    let (_stdout, stderr, success) = run_crustc(&["emit-ts", source.to_str().unwrap()]);
    assert!(!success);
    assert!(stderr.contains(
        "backend `ts` requires `crustc build` with a manifest to resolve external bindings"
    ));

    let _ = fs::remove_file(source);
}
