# Crustacean Roadmap

This roadmap turns the current spec work into a sequence that can produce a real compiler quickly.

This document is implementation-first.
For the post-MVP source-language evolution plan, see `LANGUAGE_ROADMAP.md`.

## Phase 0: Freeze The MVP

Deliverables:

- treat `outline.md` as the `v0.1` source-language authority
- keep `ir-response.md` as future-facing IR guidance
- keep `structure.md` as architecture inspiration, not an immediate requirement
- lock the implementation boundary in `MVP_DECISIONS.md`

Exit condition:

- no more `v0.2` features are allowed to leak into the `v0.1` parser or checker plan

## Phase 1: Canonical Examples

Create a tiny set of official examples that every tool and prompt should use:

- one hello-world-like function
- one arithmetic function
- one record example
- one result-returning function

Exit condition:

- every example is valid under the same canonical formatting rules

## Phase 2: Reference Compiler Skeleton

Create a small Rust workspace with these pieces:

- lexer
- parser
- AST definitions
- diagnostics
- CLI entrypoint

Recommended CLI shape:

```text
crustc check examples/hello.crs
crustc parse examples/hello.crs
crustc emit-ts examples/hello.crs
```

Exit condition:

- the parser can read one file and print a stable AST or diagnostic output

## Phase 3: Typed HIR

Add:

- name resolution for a single module
- type checking for expressions and statements in the MVP subset
- typed HIR that carries resolved types on expressions

Exit condition:

- invalid programs fail with readable diagnostics
- valid programs lower into a stable typed HIR dump

## Phase 4: First Backend

Implement a first backend after the parser and typed HIR are stable.

TypeScript is still a reasonable first emission target even with a Rust compiler, because it keeps output inspection simple.

Support:

- records
- enums
- functions
- locals
- control flow
- option/result values

Exit condition:

- at least two examples compile into valid TypeScript and run correctly

## Phase 5: Portability Hardening

Before adding more surface features, define semantics that matter across backends:

- module naming and file layout
- import resolution
- indexing failure behavior
- standard library vs intrinsic boundaries
- formatting rules used for LLM generation

Exit condition:

- the emitted first backend reflects semantics you are willing to preserve in Go and C#

## Phase 6: Additional Backends

After the TypeScript backend feels stable:

- add Go backend
- add C# backend
- compare output shapes and semantic mismatches

Exit condition:

- the same example suite compiles for all three backends

## Phase 7: Post-MVP Language Evolution

Only after the MVP is proven should you expand the source language in deliberate layers:

- `v0.2`: ergonomic portable core
- `v0.3`: generics plus algebraic data handling
- `v0.4`: abstraction features such as traits/interfaces

Recommended `v0.2` focus:

- local `let` inference only
- type aliases
- clearer index safety
- standard option/result helpers
- better collection APIs
- slightly stronger import/module rules

Recommended `v0.3` focus:

- generics
- tagged enums with payloads
- pattern matching
- richer module system

Recommended `v0.4` focus:

- traits/interfaces
- constrained generics
- effect/error improvements

The important rule is still:

- add each new surface feature only after defining its HIR form and backend lowering rules
- avoid adding methods early unless free functions, generics, and `match` prove insufficient

## Practical Weekly Plan

If you want a concrete near-term sequence, use this:

1. Finalize `MVP_DECISIONS.md`
2. Add `examples/` fixtures
3. Scaffold the Rust workspace
4. Implement lexer and parser
5. Implement AST printer snapshots
6. Add type checking and typed HIR
7. Emit TypeScript

That is the shortest path from design docs to a real, testable language project.
