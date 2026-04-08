# Crustacean

Crustacean is a human-readable, statically typed source language designed to be easy for both beginners and LLMs to write while still lowering cleanly into multiple target languages.

The project now has a working Rust reference compiler, a typed HIR, a formatter, semantic checking, and emitters for the current easy-tier backends.

The main design and implementation documents are:

- `outline.md`: the core source-language spec currently synced through the `v0.2` surface
- `V0_2_SPEC.md`: concrete `v0.2` language specification
- `V0_3_PRE_SPEC.md`: pre-spec that drove the current `v0.3` implementation work
- `V0_4_ASYNC_PRE_SPEC.md`: pre-spec for capability-based `async`
- `LANGUAGE_ROADMAP.md`: planned language evolution beyond the current core
- `ir-response.md`: typed IR and lowering ideas
- `structure.md`: compiler architecture ideas
- `BACKEND_PORTABILITY.md`: backend portability contract for current and future targets

## Current Status

Crustacean is no longer just an MVP sketch. The repository currently includes:

- a Rust workspace compiler centered on `crustc`
- a lexer, recursive-descent parser, formatter, semantic lowering pass, and typed HIR
- source-span-aware diagnostics
- backend emission for `TypeScript`, `JavaScript`, `Python`, `Go`, `C#`, and `Java`
- parser, lowering, backend, formatter, and CLI snapshot tests

The implemented language surface now includes the `v0.2` core plus the planned `v0.3` additions that were important enough to stop doc drift:

- declaration-site generics
- tagged enums with single payload values
- statement-form `match`
- `use ... exposing ...`

## Current CLI Compiler

The repository now includes a working Rust CLI compiler named `crustc`.

Current commands:

- `crustc build [manifest-path]`: load `crustacean.toml`, select one backend, emit into `out_dir`, and generate backend package metadata where supported
- `crustc lex <path>`: print lexer tokens for a `.crs` file
- `crustc parse <path>`: parse source and print the AST
- `crustc check <path>`: parse and type-check a module
- `crustc lower <path>`: lower the AST into typed HIR and print it
- `crustc fmt <path>`: print canonical formatted Crustacean source
- `crustc fmt <path> --write`: rewrite the file in canonical format
- `crustc fmt <path> --check`: fail if the file is not already canonically formatted
- `crustc emit-cs <path>`: emit C# from the typed HIR
- `crustc emit-java <path>`: emit Java from the typed HIR
- `crustc emit-js <path>`: emit JavaScript from the typed HIR
- `crustc emit-py <path>`: emit Python from the typed HIR
- `crustc emit-ts <path>`: emit TypeScript from the typed HIR
- `crustc emit-go <path>`: emit Go from the typed HIR

If you are running from the workspace root during development, the common form is:

```bash
cargo run -p crustc -- <command> <path>
```

Examples:

```bash
cargo run -p crustc -- check examples/hello.crs
cargo run -p crustc -- parse examples/safe_divide.crs
cargo run -p crustc -- lower examples/safe_divide.crs
cargo run -p crustc -- emit-cs examples/collections.crs
cargo run -p crustc -- emit-java examples/collections.crs
cargo run -p crustc -- emit-js examples/collections.crs
cargo run -p crustc -- emit-py examples/collections.crs
cargo run -p crustc -- emit-ts examples/collections.crs
cargo run -p crustc -- emit-go examples/collections.crs
cargo run -p crustc -- build crustacean.toml
cargo run -p crustc -- fmt examples/hello.crs --check
```

## Project Manifest

The compiler now supports a first repo-root project manifest named `crustacean.toml`.

The initial manifest slice is designed for:

- choosing exactly one build target at a time
- defining `entry` and `source_roots`
- declaring portable package aliases such as `lodash`
- mapping those aliases to backend-specific packages for the selected target
- validating an optional capability allow-list during `crustc build`
- carrying source-level external binding metadata for selected backends

Canonical direction:

```toml
[project]
name = "my-app"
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
```

Run it with:

```bash
cargo run -p crustc -- build crustacean.toml
```

The current `build` flow emits exactly one backend at a time. For `ts` and `js`, it also writes `package.json` into the configured `out_dir`.

The first source-level external binding slice uses typed function declarations plus `external binding <packageAlias.member>`:

```text
function chunkText
    visibility public
    external binding lodash.chunk
    parameter items as list of text
    parameter size as integer
    returns list of list of text
end
```

When built with a matching manifest, `ts` and `js` emit this as a typed wrapper around a host-library import. A concrete example project lives in `examples/external_lodash/`. See `MANIFEST_SPEC.md` for the full schema, validation rules, and current non-goals.

## Current Compiler Pipeline

Today, the compiler supports this pipeline:

1. Load a single `.crs` file directly, or load a `crustacean.toml` manifest that points at one entry file.
2. Lex it into tokens with byte-backed source spans.
3. Parse it into an AST with line and span metadata.
4. Lower it into typed HIR with semantic validation.
5. Emit a target backend from HIR or print intermediate structures for debugging.
6. When building from a manifest, write emitted files and target metadata into the configured output directory.

Diagnostics currently include line and column ranges when the compiler can identify an exact source span.

## Current Language Coverage

The current compiler supports:

- modules and `use` declarations
- import aliasing and `use ... exposing ...`
- record declarations
- enum declarations, including tagged enum variants with zero or one payload value
- type aliases
- function declarations with explicit `visibility`, optional `effects pure`, repeated `parameter` lines, `returns`, and optional `external binding <packageAlias.member>`
- declaration-site generics on functions, records, enums, and aliases
- explicit local types plus inferred local `let`
- `let`, `set`, `if`, `while`, `for each`, `match`, and `return`
- primitive types plus named, generic, `function`, `pair`, `list`, `map`, `optional`, `result`, and `task` types
- standard HTTP types `httpClient`, `httpRequest`, and `httpResponse`
- standard file capability type `fileSystem`
- literals for integers, decimals, booleans, text, pairs, lists, and maps
- calls, lambdas, member access, indexing, `wait for`, unary operators, and binary operators
- `match` patterns for literals, `any`, `some` / `none`, `ok` / `error`, and enum variants
- record literals
- qualified enum construction
- asynchronous function declarations with `runs asynchronously`
- builtin helpers such as `get`, `length`, `contains`, `append`, `toText`, `toJson`, `sendHttp`, `readTextFile`, `startsWith`, `endsWith`, `trim`, `uppercase`, `lowercase`, `split`, `replaceAll`, `join`, `absolute`, `minimum`, `maximum`, `transform`, `filter`, `currentUnixSeconds`, `currentUnixMilliseconds`, `isSome`, `isNone`, `valueOr`, `isOk`, and `isError`
- canonical source formatting with `fmt`, `fmt --write`, and `fmt --check`

## Current Backend Coverage

The current easy-tier backends are:

- `TypeScript`
- `JavaScript`
- `Python`
- `Go`
- `C#`
- `Java`

All six backends now emit real code for the current `v0.3` surface, including generic declarations, tagged enums, and statement-form `match`.

The parser, formatter, and type checker now support the controlled-English async surface:

- `runs asynchronously`
- `task of <type>`
- `call <function> with <arguments>`
- `call <function> with <arguments> asynchronously`
- `wait for <expression>`

Backend emission now lowers the controlled-English async surface for:

- `TypeScript`
- `JavaScript`
- `Python`
- `C#`

`Go` and `Java` still reject async modules with a clear capability error until their lowering strategy is implemented.

The first explicit HTTP capability slice now lowers for:

- `Python`
- `Go`
- `C#`
- `Java`

`TypeScript` and `JavaScript` currently reject `sendHttp(...)` with a clear capability error rather than silently weakening the behavior.

The first explicit file capability slice now lowers for all six easy-tier backends with `fileSystem` plus `readTextFile(...)`.

The first manifest-backed external binding slice now lowers for:

- `TypeScript`
- `JavaScript`

`Python`, `Go`, `C#`, and `Java` currently reject external bindings with a clear capability error. Direct `emit-ts` and `emit-js` also reject external bindings unless the compiler is invoked through `crustc build` with a manifest.

The best source files to inspect for the supported surface today are:

- `examples/hello.crs`
- `examples/records.crs`
- `examples/safe_divide.crs`
- `examples/status.crs`
- `examples/collections.crs`
- `examples/async.crs`
- `examples/pairs.crs`
- `examples/files.crs`
- `examples/external_lodash/src/main.crs`
- `examples/json.crs`
- `examples/http.crs`
- `examples/stdlib.crs`
- `examples/time.crs`
- `examples/v0_2.crs`
- `examples/v0_3.crs`

## Canonical Style

Crustacean is moving toward a controlled-English syntax with one preferred form for each construct.

- use exactly one syntax form for each construct
- start declaration lines with a keyword that identifies the line's purpose
- use `function <name>` for function declarations
- use `visibility <level>` for function visibility
- use `effects pure` when a function must remain free of portable runtime-failure effects
- use `parameter <name> as <type>` for every function parameter
- use `returns <type>` for function return types
- use `function taking <type> and <type> returning <type>` for function types
- use `pair of <type> and <type>` for lightweight multi-value values
- use `runs asynchronously` when a function may complete later
- use `call <function-name> with <expression>` for function calls
- use `task of <type>` for asynchronous values that complete later
- use `call <function-name> with <expression> asynchronously` to begin asynchronous work without waiting immediately
- use `wait for <expression>` to pause until an asynchronous result is ready
- use `wait for` only inside functions marked `runs asynchronously`
- use `value <expression>` lines inside `list` blocks
- use `first <expression>` and `second <expression>` lines inside `pair` blocks
- use `key <expression> value <expression>` lines inside `map` blocks
- use `value in <collection> at index <expression>` for list access
- use `value in <collection> for key <expression>` for map access
- use `set value in <collection> at index <expression> to <expression>` for list updates
- use `set value in <collection> for key <expression> to <expression>` for map updates
- use `when true then`, `when "text" then`, or `when 1 then` for literal match arms
- use `when any then` for the fallback match arm
- use `return <expression>` only for executable return statements inside function bodies
- do not use prose connectors like `and` in declarations

Canonical function shape:

```text
function add
    visibility public
    parameter left as integer
    parameter right as integer
    returns integer
begin
    return left + right
end
```

Canonical pure function shape:

```text
function displayName
    visibility public
    effects pure
    parameter name as text
    returns text
begin
    return call trim with name
end
```

Canonical time helper shape:

```text
function issuedAtLabel
    visibility public
    returns text
begin
    let createdAt as integer = call currentUnixSeconds
    return call toText with createdAt
end
```

Canonical JSON helper shape:

```text
function serializeScores
    visibility public
    returns text
begin
    let payload as map of text to list of integer = map
    begin
        key "ada" value list
        begin
            value 1
            value 2
        end
    end
    return call toJson with payload
end
```

Canonical HTTP capability shape:

```text
function fetchUsers
    visibility public
    parameter client as httpClient
    returns result of httpResponse or text
begin
    let request as httpRequest = (httpRequest with
        method = "GET"
        path = "/users"
        headers = map
        begin
        end
        body = ""
    )
    return call sendHttp with client, request
end
```

Canonical file capability shape:

```text
function readConfig
    visibility public
    parameter files as fileSystem
    returns result of text or text
begin
    return call readTextFile with files, "config.txt"
end
```

Canonical async shape:

```text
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
```

Canonical lambda shape:

```text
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
```

Canonical pair shape:

```text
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
```

## Immediate Scope

Use `README.md` for the current project summary.

Use `ROADMAP.md` as the implementation sequence.

Use `BACKEND_PORTABILITY.md` as the contract for backend-facing semantic decisions.

Use `LANGUAGE_ROADMAP.md` plus the version spec documents to understand where the language should grow next.

Use `CONTRIBUTING.md` for contributor workflow, validation steps, and contribution expectations.

## Suggested Near-Term Repo Shape

Once you are ready to scaffold code, a simple starting layout would be:

```text
crustacean/
├── README.md
├── MVP_DECISIONS.md
├── ROADMAP.md
├── outline.md
├── ir-response.md
├── structure.md
├── examples/
└── crates/
```

Where:

- `examples/` holds canonical `.crs` programs used for tests
- `crates/` holds the Rust workspace crates for the reference compiler

## Core Product Idea

The best version of Crustacean is not "English as code."
It is a constrained, canonical language with:

- one obvious syntax for each concept
- explicit types at boundaries
- explicit blocks
- deterministic semantics
- minimal surface area relative to the power it provides

That combination is what will make it easy for LLMs to generate reliably.

## License

This repository is dual-licensed under:

- `MIT`
- `Apache-2.0`

You may use this project under either license, at your option.

The canonical license texts live in:

- `LICENSE-MIT`
- `LICENSE-APACHE`

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in Crustacean is dual-licensed as `MIT OR Apache-2.0`.
