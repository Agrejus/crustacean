# Crustacean Backend Portability Contract

This document defines the portability rules for Crustacean backends.

Its purpose is to help the project move quickly on the easy-tier targets without making decisions that would block medium-tier or hard-tier targets later.

## Purpose

Crustacean should not be designed around the quirks of one backend.

Instead:

- the source language should have its own semantics
- the typed HIR and future IR should preserve those semantics explicitly
- each backend should translate those semantics into a target language
- helper runtimes are allowed when a target does not have an exact native equivalent

This means the project should prefer:

- semantic preservation first
- readable generated code second
- idiomatic output third

Idiomatic output matters, but correctness matters more.

## Tier Strategy

### Easy Tier

The first backend wave should target:

- TypeScript
- JavaScript
- Go
- C#
- Java
- Python

These targets are the immediate portability goal.

### Medium Tier

Future expansion should stay compatible with:

- Rust
- Kotlin
- Swift

These targets are not required for the first backend wave, but current decisions should not make them much harder than necessary.

### Hard Tier

The design should also avoid obviously blocking:

- C++

Other languages may be added later, but this document is meant to keep the design portable across the most important mainstream target families first.

## Core Rule

Crustacean semantics must be stricter than the loosest target language.

That means:

- no backend may silently weaken type meaning
- no backend may rely on target-language null behavior as a language guarantee
- no backend may treat exceptions as the primary semantic model unless the Crustacean language feature explicitly says so
- no backend may invent target-specific meaning for mutation, collection access, or control flow

If a target cannot express a Crustacean feature directly, the backend should:

1. lower through typed HIR or IR
2. emit a small explicit runtime helper
3. preserve the language-level behavior

## Non-Negotiable Semantic Decisions

These rules should be treated as part of the language contract, not backend implementation details.

### 1. Explicit Typing Is The Source Of Truth

Even when a target language is dynamic, Crustacean should still compile from a typed model.

Implications:

- JavaScript and Python backends still compile from typed HIR
- TypeScript, Go, Java, and C# do not define the language model by themselves
- future Rust, Kotlin, and Swift backends should see the same semantic information

### 2. No Null As Core Semantics

Crustacean should not use target nullability as the meaning of absence.

Use explicit language constructs instead:

- `optional T`
- `some value`
- `none`

Backend guidance:

- targets may lower option values to helper types or tagged structures
- targets with native option-like conventions may still use helpers first if that keeps semantics consistent

This is especially important for Rust, Swift, and Kotlin compatibility later.

### 3. Result Values Are Values, Not Exceptions

Crustacean `result of T or E` must be preserved as a value-level success or error model.

Implications:

- do not lower result to thrown exceptions by default
- exceptions may exist inside helper runtimes or failure paths for runtime checks, but not as the semantic meaning of `result`
- backends should preserve the distinction between `ok value` and `error value`

This keeps the model portable to Rust-style and Swift-style error handling later.

### 4. Indexing Must Have Defined Failure Semantics

Indexing cannot remain target-defined.

Current portability rule:

- list indexing is bounds-checked
- map indexing is presence-checked
- failed indexing is a runtime failure unless and until the language defines a safer alternative

Backend guidance:

- emitting helper functions for indexing is acceptable
- helpers must implement the same failure behavior across targets
- backends must not silently return `undefined`, `null`, zero values, or default-initialized values

This matters immediately for JavaScript and Python, and it keeps the model compatible with Rust and Swift later.

### 4.1 Minimal Purity Rule

The current core also defines a small effect boundary with `effects pure`.

Current rule:

- pure functions may not rely on operations whose portable semantics are runtime failure
- this currently includes direct indexing and calls to functions that are not also declared pure
- pure functions may not observe ambient runtime state such as the current wall-clock time
- pure functions may not also be asynchronous

Short-term JSON note:

- the first JSON helper slice is `toJson(...)`
- it currently applies only to the explicitly documented JSON-compatible subset
- backends must preserve the same encoded content, including lexicographically sorted object keys

Short-term HTTP note:

- the first HTTP capability slice is `sendHttp(httpClient, httpRequest)`
- the capability must be explicit in source as a value passed through parameters and calls
- backends may implement it with small explicit helpers where reasonable
- backends that cannot preserve the intended HTTP behavior must reject with a clear capability error
- `effects pure` functions may not use HTTP capability operations

Short-term file note:

- the first file capability slice is `readTextFile(fileSystem, path)`
- the capability must be explicit in source as a value passed through parameters and calls
- backends may implement it with small explicit helpers where reasonable
- `effects pure` functions may not use file capability operations
- the initial slice is intentionally text-oriented and does not yet define writes, streams, or binary data

Short-term manifest/package note:

- the first project manifest slice lives in repo-root `crustacean.toml`
- it chooses one backend target at a time and carries package metadata separately from Crustacean source
- `ts` and `js` may generate `package.json` from manifest package mappings
- `ts` and `js` may also consume manifest metadata for typed `external binding <packageAlias.member>` wrappers
- other backends may accept the same metadata shape even when they do not yet emit dependency files
- manifest package aliases still do not imply a full general interop layer across all backends

This is intentionally small, but it gives the language an explicit place to grow future effect and capability rules.

### 5. Collections Must Have Language-Level Meaning

Crustacean `list` and `map` are language concepts, not just syntax sugar for one target's collection library.

Required guarantees:

- list preserves order
- map preserves key/value association
- type checking is based on Crustacean element types, not target inference quirks
- empty collections require contextual typing unless the language later defines another rule

Backend runtime helpers are allowed where needed.

### 6. Mutation Must Stay Explicit

Crustacean should keep mutation explicit in the source language.

Current rule:

- bindings are immutable by default
- mutation requires `set`
- backends must not silently convert immutable language constructs into semantically mutable ones

This keeps the model compatible with Rust and easier to reason about for LLM generation.

### 7. Control Flow Must Stay Structured

The language should preserve structured, deterministic control flow.

Current portable set:

- `if`
- `while`
- `for each`
- `return`

Backend guidance:

- structured lowering is preferred over clever target-specific rewrites
- emitted code should make control flow easy to inspect in all targets

### 8. Data Modeling Must Stay Explicit

Records and enums should remain first-class source concepts.

Implications:

- records represent named structured data
- enums represent closed tagged value sets
- backends should preserve the closed-world meaning of enums even if the target language lacks a perfect native construct

For example:

- TypeScript may emit string unions
- Go may emit typed string constants
- Java and C# may emit enums or sealed-like representations depending on feature shape
- Python and JavaScript may use explicit value objects or constants when necessary

## Backend Architecture Rule

All backends should compile from the same semantic core.

Recommended shape:

1. Crustacean source
2. parser
3. typed HIR
4. lowered portable IR
5. target backend
6. optional target runtime helpers

Short-term note:

- today the repo already lowers into typed HIR and emits directly from there
- that is acceptable for the MVP
- before several additional backends are added, a more explicit backend-facing IR should be introduced if HIR starts carrying too much frontend detail

## Allowed Backend Runtime Support

Backends are allowed to ship a small runtime support layer.

That support layer must be:

- explicit
- minimal
- stable
- semantically justified

Acceptable helper areas:

- option/result value representation
- checked indexing
- collection helpers
- equality helpers if needed later

Not acceptable:

- large target-specific standard libraries that redefine the language informally
- hidden behavior that exists in one backend but not others

## Easy-Tier Backend Expectations

### TypeScript

Role:

- reference readable backend
- easiest target for early inspection

Should preserve:

- strong generated type information
- explicit helper types for option/result where needed
- checked indexing helpers

### JavaScript

Role:

- runtime-oriented dynamic target

Should preserve:

- same semantics as TypeScript output
- helper-based modeling where static types are absent

Important:

- JavaScript must not become the semantic baseline just because it is permissive

### Go

Role:

- simple compiled systems target

Should preserve:

- explicit structs and typed constants where possible
- helper functions for checked indexing and value wrappers

Important:

- Go zero values must not silently stand in for Crustacean absence or failure

### C#

Role:

- mainstream static OO target

Should preserve:

- explicit modeling of records, enums, option, and result
- predictable value semantics rather than exception-driven semantics

### Java

Role:

- mainstream static cross-platform target

Should preserve:

- explicit wrappers where the language lacks lightweight algebraic data types
- clear generated class or record structure

Important:

- avoid baking in inheritance-heavy output as the semantic baseline

### Python

Role:

- accessible scripting target

Should preserve:

- the same language semantics despite Python being dynamic
- helper-based option/result modeling when needed

Important:

- Python backend correctness matters more than making the first version look maximally idiomatic

## Constraints For Medium And Hard Tiers

Current decisions should stay compatible with these future needs:

### Rust

- explicit absence and error values
- explicit mutation
- deterministic collection and indexing behavior
- no dependence on null or exceptions

### Kotlin And Swift

- explicit optional and result semantics
- structured control flow
- predictable data modeling for records and enums

### C++

- explicit semantic model with helper runtimes where necessary
- no hidden GC assumptions
- no dependence on dynamic dispatch as the default meaning of language constructs

## Feature Acceptance Rule

No new source-language feature should be added unless all of these are written down first:

1. source-language meaning
2. typed HIR representation
3. backend portability concerns
4. fallback helper-runtime requirements
5. how the feature maps to the easy-tier targets
6. whether it risks blocking Rust, Kotlin, Swift, or C++

This rule matters especially for:

- type aliases
- generics
- pattern matching
- methods
- richer module features
- traits or interfaces

## Practical Decision Summary

For the next stage of the project:

- prioritize the easy-tier backends
- keep the source language strict and explicit
- preserve semantics in typed HIR and future IR
- use small helper runtimes where targets differ
- do not let JavaScript, Python, or exceptions define the language model
- do not let one static backend define the source language either

The portability goal is:

- one language
- one semantic contract
- multiple reasonable backends

Not:

- one syntax that changes meaning depending on the target
