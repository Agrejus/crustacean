# Crustacean Language Roadmap

This document describes how the source language should grow after the `v0.1` MVP.

It is intentionally separate from `ROADMAP.md`.
`ROADMAP.md` is about building the compiler.
This file is about evolving the language itself without losing the original goals:

- easy to read
- easy for LLMs to generate reliably
- easy to compile across many backends
- strict enough to avoid semantic surprises

## Design Principles

The next versions of Crustacean should follow these rules:

- prefer portable semantics over target-specific convenience
- prefer explicitness at boundaries and inference only where it reduces noise safely
- prefer free functions before methods
- prefer small, composable features over large paradigm shifts
- add syntax only after the HIR and backend story are clear

## Current `v0.1` Baseline

Today the language already has:

- modules and `use`
- records and enums
- functions
- explicit types
- `let`, `set`, `if`, `while`, `for each`, `return`
- lists, maps, `optional`, and `result`
- record construction, calls, member access, and indexing

The main gaps are not "missing fundamentals."
The gaps are mostly in ergonomics and in defining semantics more tightly for long-term portability.

## Proposed Version Strategy

Use three post-MVP language layers:

1. `v0.2`: ergonomic portable core
2. `v0.3`: reusable abstractions and algebraic data handling
3. `v0.4`: abstraction layer

This keeps the language teachable while still moving toward richer libraries and medium-tier backends.

Working spec documents:

- `V0_2_SPEC.md`: concrete `v0.2` syntax and semantics
- `V0_3_PRE_SPEC.md`: pre-spec for generics, tagged enums, and `match`
- `V0_4_ASYNC_PRE_SPEC.md`: pre-spec for capability-based `async`

## Feature Tiers

Crustacean should distinguish between three kinds of language features:

### 1. Portable core

These features must behave consistently across all supported backends.

Examples:

- records
- plain enums
- control flow
- lists, maps, `optional`, and `result`
- `v0.2` helper functions
- `v0.3` generics, tagged enums, and `match`

### 2. Capability features

These features are part of the language, but a backend may only accept them if
it can either:

- support them natively
- lower them to an equivalent runtime model

Otherwise the backend must reject the program with a clear capability error.

Important rule:

- capability features must not be silently ignored

This rule is especially important for semantics that affect ordering,
concurrency, failure behavior, or resource management.

### 3. Backend extensions

These are target-specific conveniences and should be avoided unless the project
has a very strong reason to add them later.

The language should stay centered on the portable core plus carefully chosen
capability features.

## `v0.2`: Ergonomic Portable Core

Goal:
Make Crustacean more pleasant and precise without changing its basic programming model.

Add:

- local type inference for `let` with initializer only
- type aliases
- clearer indexing semantics
- standard option/result helpers
- better collection APIs
- stronger same-project module/import rules

Do not add yet:

- generics
- pattern matching
- methods
- traits/interfaces
- classes
- async

### `v0.2` feature details

#### 1. Local Type Inference

Allow inference only for local bindings with an initializer:

```text
let count = 0
let name = "Ada"
let active = true
```

Keep these explicit:

- function parameters
- return types
- record fields
- top-level declarations

Reason:
This reduces repetition without making generated code ambiguous.

#### 2. Type Aliases

Add:

```text
define userId as alias of integer
define emailAddress as alias of text
```

Reason:
Aliases improve readability before generics arrive.
They also reduce repetition in `result` and collection-heavy signatures.

#### 3. Clear Index Safety

The language should stop leaving indexing behavior vague.

Recommended rule:

- `items[index]` is checked indexing
- out-of-range list access fails deterministically
- missing map key access fails deterministically
- safe access should be available as library functions that return `optional T`

Recommended helper forms:

```text
get(items, 0)
get(scores, "ada")
```

with results:

- `get(list of T, integer) -> optional T`
- `get(map of K to V, K) -> optional V`

Reason:
This keeps `[]` available while giving beginners and LLMs a safer canonical form.

#### 4. Standard Option/Result Helpers

Add a very small standard helper surface:

```text
isSome(name)
isNone(name)
isOk(result)
isError(result)
valueOr(name, "guest")
```

Reason:
Once `optional` and `result` exist, users need a standard way to inspect and unwrap them.

#### 5. Better Collection APIs

Add a tiny standard collection surface:

```text
length(users)
contains(users, "ada")
append(users, 4)
```

Keep the standard library intentionally small.
The goal is to stabilize semantics, not to design a huge runtime.

#### 6. Stronger Import Rules

Move from syntax-only `use` toward conservative semantics:

- same-project resolution only
- deterministic file-to-module mapping
- no package manager concerns yet

Potential `v0.2` additions:

```text
use app.auth as auth
use app.math exposing add, subtract
```

If this feels too large for `v0.2`, keep aliasing and selective import for `v0.3`.

## `v0.3`: Reusable Abstractions And Algebraic Data

Goal:
Make Crustacean expressive enough for reusable libraries and richer domain models.

Add:

- generics
- tagged enums with payloads
- pattern matching
- richer module system

Defer unless clearly necessary:

- methods

### `v0.3` feature details

#### 1. Generics

Recommended syntax:

```text
function first of T
    visibility private
    parameter items as list of T
    returns optional T
begin
    return get(items, 0)
end
```

And:

```text
define box of T as record with
    value as T
end
```

Reason:
Generics are the main unlock for reusable libraries.

#### 2. Tagged Enums With Payloads

Recommended direction:

```text
define authResult as enum with
    success user
    invalidPassword
    lockedOut text
end
```

Reason:
This is the natural next step after plain enums, `optional`, and `result`.

#### 3. Pattern Matching

Recommended syntax:

```text
match result
    when ok value then
        return value
    when error message then
        return 0
end
```

Design rule:

- if tagged enums are added, `match` should land in the same version
- backends must have a clear lowering strategy before the feature is accepted

#### 4. Richer Module System

This is the point to add more expressive imports if they were deferred from `v0.2`.

Examples:

```text
use app.auth as auth
use app.math exposing add, subtract
```

## `v0.4`: Capability And Abstraction Layer

Goal:
Add carefully scoped capability features and higher-level abstraction only after
the generic algebraic core is stable.

Add:

- `async` / `await`
- `promise of T`
- traits/interfaces
- constrained generics
- effect/error improvements

Possible reconsideration:

- methods, if they still make the language clearly easier to read and generate

Do not rush this phase.
It changes the feel of the language more than any earlier version.

### `v0.4` capability rule

This is the version where the roadmap should stop pretending every valuable
feature belongs in the always-portable core.

Recommended rule:

- `async` is a capability feature
- unsupported backends must reject async programs clearly
- unsupported backends must not silently erase async semantics

See `V0_4_ASYNC_PRE_SPEC.md` for the concrete first-pass async proposal.

## Why Methods Are Deferred

Methods are not forbidden forever.
They are simply lower priority than:

- clearer semantics
- generics
- pattern matching
- small standard helpers

Free functions are easier to teach, easier for LLMs to generate consistently, and easier to lower across backends.
If the language remains readable with free functions plus generics, methods may stay optional or minimal.

## Acceptance Rule For New Features

Before adding a new source-language feature, answer all of these:

1. Does it make beginner code easier to read?
2. Does it make LLM generation more reliable rather than more flexible?
3. Does it have a clear typed HIR form?
4. Does it have portable semantics across easy-tier and medium-tier backends?
5. Can it be formatted canonically with little ambiguity?

If the answer is "no" to any of those, the feature should probably wait.

## Recommended Immediate Next Doc Changes

If this roadmap is adopted, the language docs should reflect:

- `v0.2` is about ergonomics and semantic clarity
- `v0.3` is about generics and `match`
- methods are deferred until later evaluation
- indexing and standard helpers are first-class design decisions, not side notes
