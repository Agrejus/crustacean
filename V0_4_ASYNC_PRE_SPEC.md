# Crustacean `v0.4` Async Pre-Spec

This document defines the first controlled-English async surface for Crustacean.

The goal is not to mimic programmer shorthand like `async` and `await`.
The goal is to make asynchronous work readable for beginners, easy for LLMs to
generate, and explicit about when work starts and when execution waits.

## 1. Goals

The first async release should:

- use controlled-English phrases instead of symbolic or abbreviated syntax
- keep one canonical declaration form and one canonical waiting form
- make task creation explicit
- fit the current AST -> typed HIR -> backend emission architecture
- reject unsupported backends clearly instead of silently changing semantics

## 2. Canonical Source Syntax

### 2.1 Async functions

```text
function fetchScore
    visibility public
    runs asynchronously
    parameter name as text
    returns integer
begin
    return 10
end
```

`runs asynchronously` means the function may complete later.

### 2.2 Waiting for a result

```text
let score as integer = wait for call fetchScore with name
return wait for call fetchScore with name
```

`wait for <expression>` pauses until the asynchronous result is ready.

### 2.3 Explicit tasks

```text
let pendingScore as task of integer = call fetchScore with name asynchronously
let score as integer = wait for pendingScore
```

`call <expression> asynchronously` begins asynchronous work and returns a task.

### 2.4 Task type

```text
task of integer
task of text
task of result of text or errorInfo
```

`task of T` represents an asynchronous value that will complete later.

### 2.5 Canonical call shape

```text
call fetchScore with name
call fetchScore with "ada"
call add with left, right
```

For zero-argument calls, the canonical form is still explicit:

```text
call fetchAdaScore
call fetchAdaScore asynchronously
wait for call fetchAdaScore
```

## 3. Core Semantics

The first async version should use these rules:

1. A function marked with `runs asynchronously` still declares `returns T`, but
   calling it produces an asynchronous result.
2. `wait for <expression>` may be used with:
   - an async function call
   - a task value
   - only from inside a function marked `runs asynchronously`
3. `call <expression> asynchronously` may be used with an async function call and returns
   `task of T`.
4. Non-async functions may use async functions only through `wait for` or
   `call ... asynchronously`.
5. A bare call without `call` is not the preferred surface. The language should
   keep both invocation and waiting explicit.

## 4. Type Rules

The checker should enforce:

- `task of T` is a first-class type
- `wait for task of T` has type `T`
- `call <async-call> asynchronously` has type `task of T`
- `call ... asynchronously` is invalid on non-async functions
- `wait for` is invalid on non-task expressions
- direct async calls outside `wait for call ...` and `call ... asynchronously` are invalid

## 5. First-Version Scope

The first async release should support:

- `runs asynchronously` on function declarations
- `task of T`
- `call <expression> asynchronously`
- `wait for <expression>`
- canonical `call ... with ...` syntax for function invocation

It should not yet support:

- async lambdas
- async generators or streams
- cancellation keywords
- scheduler or executor control
- async methods
- backend-specific exception semantics

## 6. Capability Model

Async remains a capability feature, not part of the always-portable core.

Each backend must do exactly one of these:

1. preserve async semantics natively
2. lower async through an explicit runtime model
3. reject async modules with a clear capability error

Backends must not silently erase async behavior.

## 7. Current Compiler State

The current compiler now supports:

- parsing the controlled-English async syntax
- formatting it canonically
- lowering it into typed HIR
- type-checking task usage
- rejecting `emit-*` for async modules until backend lowering exists

## 8. Recommended Backend Direction

Expected future directions:

- `TypeScript`: native `async` / `await` or explicit promise helpers
- `JavaScript`: native `async` / `await` or explicit promise helpers
- `Python`: native `async` / `await`
- `C#`: native `async` / `await`
- `Java`: `CompletableFuture` or equivalent explicit runtime model
- `Go`: explicit runtime strategy or clear temporary rejection

## 9. Recommended Next Steps

1. decide the first backend lowering strategy for the easy-tier targets
2. define how async interacts with `result` and backend exceptions
3. decide whether `wait for` remains legal in non-async functions long-term
4. extend examples and diagnostics around task-heavy flows
