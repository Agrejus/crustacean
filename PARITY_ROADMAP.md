# Crustacean Parity Roadmap

This document describes what Crustacean is still missing before it can approach practical parity with `C#`, `TypeScript`, `JavaScript`, and `Python`.

The goal is not to clone those languages one-to-one.
The goal is to define:

- a portable common core
- an easy-tier parity layer for mainstream application code
- capability layers for features that should not be forced into the always-portable core

## Why A Separate Parity Roadmap

“Full parity” across `C#`, `TypeScript`, `JavaScript`, and `Python` is not a single feature list.

Those languages differ too much in:

- object models
- async runtime behavior
- error handling
- module systems
- library ecosystems
- metaprogramming and runtime reflection

Crustacean should therefore aim for:

1. a strict portable core with stable semantics
2. practical parity for easy-tier targets where semantics can still be preserved
3. explicit capability layers for features that are target-shaped rather than universally portable

## Layer 1: Portable Core

This is the part Crustacean should own directly and keep consistent across all backends.

### Already Implemented

The current compiler already supports:

- modules and `use` declarations
- records
- enums, including tagged enums
- functions
- declaration-site generics
- `match`
- `optional` and `result`
- lists and maps
- checked collection access/update rules
- explicit local mutation
- canonical formatting
- controlled-English async source syntax

### Still Missing In The Portable Core

These are the biggest core-language gaps:

- richer pattern matching
- a fuller standard library surface
- clearer long-term effect and error rules

These have now landed in the portable core:

- function types
- expression-bodied lambdas with lexical closure capture
- lightweight built-in `pair` values for portable multi-value grouping
- native async lowering for `TypeScript`, `JavaScript`, `Python`, and `C#`

### Portable Core Goal

If a feature is in the portable core:

- it should have one clear source meaning
- it should lower cleanly into typed HIR
- it should work consistently across `TypeScript`, `JavaScript`, `Python`, and `C#`
- unsupported backends should reject it clearly rather than silently changing semantics

## Layer 2: Easy-Tier Practical Parity

This layer is about making normal application code realistically expressible for:

- `TypeScript`
- `JavaScript`
- `Python`
- `C#`

This is the layer that matters if the goal is “convert real code,” not just demonstrate language ideas.

### Highest-Priority Missing Areas

#### 1. Async Backend Lowering

Current status:

- async syntax is parsed, formatted, and type-checked
- backend emission currently rejects async modules

Needed:

- lower `runs asynchronously`
- lower `wait for call ...`
- lower `call ... asynchronously`
- define task lowering strategy per easy-tier backend
- define how async interacts with `result` and backend exceptions

Without this, a large amount of modern code cannot be represented end-to-end.

#### 2. Function Values

Current status:

- Crustacean has functions, but not function types or lambdas as source-level constructs

Needed:

- function types
- lambdas
- passing functions as arguments
- returning functions
- callback-capable APIs

This is especially important for `JavaScript`, `TypeScript`, and `Python`, and still important for `C#`.

#### 3. Standard Library Expansion

Current status:

- the builtin helper set is intentionally small

Needed:

- string operations
- text formatting
- numeric helpers
- list/map transforms
- JSON encode/decode (tranche 1 now includes deterministic `toJson` for portable JSON-compatible values)
- date/time (tranche 1 now includes current Unix time helpers)
- file operations (tranche 1 now includes explicit `readTextFile` capability calls)
- HTTP/network-facing abstractions (tranche 1 now includes explicit `sendHttp` capability calls)
- hashing, random, and utility helpers

Without this, most real-world code has nowhere to live except backend-specific escape hatches.

#### 4. Richer Module And Export Model

Current status:

- module/import support is deliberately conservative
- a first `crustacean.toml` manifest now carries `entry`, `source_roots`, one selected backend target, and backend package metadata

Needed:

- stronger export controls
- more complete import forms
- clearer file-to-module mapping
- package/namespace mapping conventions
- backend-aware module boundary rules

This matters for maintainable larger programs and realistic code conversion.

#### 5. Interface-Style Abstraction

Current status:

- no traits, interfaces, or protocol-like abstraction model yet

Needed:

- interfaces or traits
- constrained generics
- a portable abstraction story that does not force inheritance-heavy semantics

This is a major gap for `C#` and `TypeScript`, and still valuable for `Python`.

#### 6. Host Interop

Current status:

- a first `crustacean.toml` manifest now exists for portable package aliases plus backend-specific package metadata
- a first typed external-binding slice now lowers through that manifest for `ts` and `js`
- that manifest layer is still not a full source-level interop system

Needed:

- richer external declarations or bindings across more backends
- controlled access to backend libraries
- capability-based escape hatches
- documented interop rules per backend

Real parity requires access to existing ecosystems, not just pure-source translation.

## Layer 3: Capability Layers

These are features that should probably not live in the always-portable core.

They may still be important, but they should be explicit capability layers.

### Likely Capability Features

- classes
- inheritance
- decorators / annotations / attributes
- exceptions as first-class source constructs
- reflection and metaprogramming
- async streams and async iteration
- framework-specific integration
- platform/runtime APIs

### Why These Should Be Deferred

They are hard to make:

- beginner-friendly
- LLM-reliable
- semantically portable
- canonically formatted

Crustacean should not let one host language’s preferences define the source-language core.

## Recommended Implementation Order

If the project goal is practical parity for the easy-tier targets, the next sequence should be:

1. async backend lowering
2. function types and lambdas
3. standard library expansion
4. richer module/export/import system
5. host interop and external bindings
6. interfaces / traits / constrained generics
7. only then reconsider classes and other object-model features

## Concrete Phase Breakdown

### Phase A: Finish The Portable Core

Add the minimum missing pieces the language itself needs:

- async emitter support
- function types
- lambdas
- richer pattern matching
- stronger standard helpers
- clearer module boundary semantics

### Phase B: Reach Easy-Tier Practical Parity

Make normal application code realistically expressible:

- JSON/data-model operations
- callback-capable APIs
- string/date/formatting helpers
- file and HTTP capability model
- host interop layer

### Phase C: Add Capability Layers Carefully

Only after the previous phases are stable:

- interfaces / traits
- constrained generics
- optional class model
- optional exception interop
- async streams and advanced concurrency

## What “Parity” Should Mean

Crustacean should aim for:

- one language
- one semantic contract
- multiple reasonable backends

It should not aim for:

- one syntax that changes meaning by backend
- one-to-one cloning of every host-language feature
- silent semantic weakening in dynamic or static targets

## Current Biggest Gaps Summary

If you want the shortest honest answer, the biggest missing parity items today are:

- async backend lowering
- lambdas and function values
- interfaces / constrained abstraction
- richer module system
- standard library breadth
- host interop
- more complete error/effect design

## Recommendation

Use this document together with:

- `README.md` for current implemented status
- `LANGUAGE_ROADMAP.md` for staged language evolution
- `BACKEND_PORTABILITY.md` for semantic constraints and portability rules
- `V0_4_ASYNC_PRE_SPEC.md` for the current async design direction

If the project continues to prioritize easy-tier targets, the best next step is:

1. finish async emission
2. add function values
3. add a real standard/interop layer

That sequence gives the highest practical parity gain without collapsing the language into a messy clone of existing ecosystems.
