# Crustacean `v0.2` Draft Specification

This document defines the proposed `v0.2` source-language additions on top of `v0.1`.

`outline.md` remains the authority for `v0.1`.
This file is the working spec for the first post-MVP language version.

The `v0.2` goal is:

- improve ergonomics
- close portability gaps
- avoid introducing a new programming model

`v0.2` is not the release for generics, pattern matching, methods, traits, classes, or async.

## 1. Scope

`v0.2` adds:

- local type inference for `let` with initializer only
- type aliases
- defined indexing semantics
- safe collection access via `get`
- standard helpers for `optional` and `result`
- slightly expanded small standard library
- conservative import aliasing

`v0.2` does not add:

- generics
- tagged enums with payloads
- pattern matching
- methods
- traits/interfaces
- classes or inheritance
- exceptions
- async or concurrency
- overloads

## 2. Design Rules

All new `v0.2` features must preserve these properties:

- the language remains easy to read aloud
- the language remains easy for LLMs to generate deterministically
- all semantics stay portable across easy-tier and medium-tier backends
- canonical formatting stays simple
- compiler lowering remains explicit and typed

## 3. Local Type Inference

### 3.1 Overview

`v0.2` allows type inference only for local `let` declarations that have an initializer.

Valid:

```text
let count = 0
let name = "Ada"
let active = true
let scores = map
begin
    key "ada" value 10
end
```

Still explicit:

```text
let count as integer = 0
```

### 3.2 Non-goals

`v0.2` does not infer:

- function parameter types
- function return types
- record field types
- enum payload types, because payload enums are not part of `v0.2`
- top-level declaration types

### 3.3 Rule

For:

```text
let name = expression
```

the declared variable type is exactly the compile-time type of `expression`.

No widening or implicit conversion is added by inference.

Example:

```text
let count = 0
```

means:

```text
let count as integer = 0
```

### 3.4 Required errors

These are compile-time errors:

- `let value` without `as TYPE` and without initializer
- `let value = []` when no contextual type is available
- `let value = {}` when no contextual type is available
- any inferred declaration whose initializer fails to type-check

### 3.5 Canonical formatting

Both explicit and inferred local declarations are canonical:

```text
let count as integer = 0
let total = 0
```

No alternate shorthand forms are added.

## 4. Type Aliases

### 4.1 Syntax

Add a new top-level declaration form:

```text
define userId as alias of integer
define emailAddress as alias of text
define scoreMap as alias of map of text to integer
define maybeName as alias of optional text
```

### 4.2 Semantics

A type alias introduces a named synonym for an existing type expression.

Aliases are transparent for type checking in `v0.2`.

That means:

- assigning `userId` to `integer` is valid
- assigning `integer` to `userId` is valid
- aliases do not create distinct nominal types in `v0.2`

Example:

```text
define userId as alias of integer

function increment
    visibility private
    parameter value as userId
    returns userId
begin
    return value + 1
end
```

### 4.3 Restrictions

These are compile-time errors:

- alias name duplicates an existing top-level type name
- alias refers to an unknown type
- alias cycles directly or indirectly

Invalid:

```text
define a as alias of b
define b as alias of a
```

### 4.4 Formatting

Canonical style:

```text
define userId as alias of integer
```

No inline comments or alternate alias keywords are introduced.

## 5. Indexing And Safe Access

### 5.1 Problem statement

`v0.1` leaves indexing failure behavior implementation-defined.
That is no longer acceptable once multiple backends exist.

### 5.2 Checked indexing

In `v0.2`, controlled-English lookup syntax is preferred:

```text
value in items at index 0
value in scores for key "ada"
```

Legacy symbolic indexing may still be accepted temporarily, but its behavior is now defined.

List indexing:

- requires integer index
- fails if index is less than `0`
- fails if index is greater than or equal to the list length

Map indexing:

- requires key type compatibility
- fails if the key does not exist in the map

Failure semantics:

- failure is deterministic
- failure is not catchable through exceptions at the source-language level
- backends may implement failure using their native runtime mechanisms, but the observable meaning must remain "program stops due to invalid indexed access"

### 5.3 Safe access helper

Add built-in function forms:

```text
get(items, 0)
get(scores, "ada")
```

Signatures:

- `get(list of T, integer) -> optional T`
- `get(map of K to V, K) -> optional V`

Semantics:

- return `some value` when access succeeds
- return `none` when access would fail

Example:

```text
function secondName
    visibility private
    parameter names as list of text
    returns optional text
begin
    return get(names, 1)
end
```

### 5.4 Guidance

For `v0.2` and later:

- `[]` is the concise checked form
- `get(...)` is the safe portable form
- official beginner examples should prefer `get(...)` when failure is part of the domain

## 6. Standard Option And Result Helpers

### 6.1 Added helpers

`v0.2` adds these built-ins:

- `isSome(optional T) -> boolean`
- `isNone(optional T) -> boolean`
- `valueOr(optional T, T) -> T`
- `isOk(result of T or E) -> boolean`
- `isError(result of T or E) -> boolean`

Examples:

```text
let nickname as optional text = some "Ada"
let visibleName = valueOr(nickname, "guest")
```

```text
let worked = isOk(resultValue)
let failed = isError(resultValue)
```

### 6.2 Semantics

For optional values:

- `isSome(some x)` is `true`
- `isSome(none)` is `false`
- `isNone(some x)` is `false`
- `isNone(none)` is `true`
- `valueOr(some x, fallback)` returns `x`
- `valueOr(none, fallback)` returns `fallback`

For result values:

- `isOk(ok x)` is `true`
- `isOk(error y)` is `false`
- `isError(ok x)` is `false`
- `isError(error y)` is `true`

### 6.3 Non-goals

`v0.2` does not add:

- `unwrap`
- `expect`
- chained combinators
- source-level exceptions or try/catch

Those can be reconsidered after `match` exists.

## 7. Standard Collection Helpers

### 7.1 Required helper surface

`v0.2` standard helpers are:

- `length(text) -> integer`
- `length(list of T) -> integer`
- `contains(text, text) -> boolean`
- `contains(list of T, T) -> boolean`
- `contains(map of K to V, K) -> boolean`
- `append(list of T, T) -> list of T`
- `toText(value) -> text` for primitive values
- `get(list of T, integer) -> optional T`
- `get(map of K to V, K) -> optional V`

### 7.2 Semantics

- `append` returns a new list
- `contains` on maps checks key presence
- `length` never fails for text or list
- helper calls are pure from the source-language perspective

### 7.3 Portability note

Backends may lower helpers as:

- intrinsics
- runtime library calls
- small emitted helper functions

But the source-level meaning must remain stable.

## 8. Import Aliasing

### 8.1 Syntax

`v0.2` adds conservative alias imports:

```text
use app.auth as auth
use examples.math as math
```

### 8.2 Semantics

Alias imports:

- are same-project only
- alias a module name, not individual symbols
- do not add package manager behavior
- do not add wildcard imports

### 8.3 Deferrals

These remain out of scope for `v0.2`:

- selective symbol imports
- re-exports
- package dependencies
- visibility modifiers beyond current exported declarations

## 9. Grammar Additions

This section uses the same informal grammar style as `outline.md`.

### 9.1 New declaration

```text
topLevelDecl        = recordDecl
                    | enumDecl
                    | functionDecl
                    | aliasDecl ;

aliasDecl           = "define" , identifier , "as" , "alias" , "of" , typeRef ;
```

### 9.2 Updated local declarations

```text
letStmt             = "let" , ["mutable"] , identifier ,
                      ( ("as" , typeRef , "=" , expression)
                      | ("=" , expression) ) ;
```

### 9.3 Updated `use`

```text
useDecl             = "use" , qualifiedIdentifier , [ "as" , identifier ] ;
```

No `exposing` syntax is included in `v0.2`.

## 10. Type Checking Rules

The `v0.2` checker must enforce:

- inferred locals always have exactly one resolved type
- alias cycles are rejected
- alias lookup is resolved before final type compatibility checks
- `get(list, index)` returns `optional T`
- `get(map, key)` returns `optional V`
- `valueOr(optional T, T)` returns `T`
- `contains(list of T, value)` requires assignable item type
- `contains(map of K to V, key)` requires assignable key type

## 11. Canonical Examples

### 11.1 Inferred locals

```text
module examples.locals

function nextCount
    visibility private
    parameter start as integer
    returns integer
begin
    let current = start
    return current + 1
end
```

### 11.2 Alias use

```text
module examples.aliases

define userId as alias of integer

function increment
    visibility private
    parameter value as userId
    returns userId
begin
    return value + 1
end
```

### 11.3 Safe access

```text
module examples.safeAccess

function lookupScore
    visibility private
    parameter scores as map of text to integer
    parameter name as text
    returns optional integer
begin
    return get(scores, name)
end
```

### 11.4 Option helper use

```text
module examples.optionHelpers

function displayName
    visibility private
    parameter nickname as optional text
    returns text
begin
    return valueOr(nickname, "guest")
end
```

## 12. Acceptance Criteria

`v0.2` is ready when:

1. the parser accepts all syntax in this document
2. the type checker enforces all new rules here
3. formatting rules remain simple and deterministic
4. at least one backend can preserve all `v0.2` semantics
5. the helper surface is stable enough that prompts can rely on it

## 13. Explicit Deferrals To `v0.3`

The following are intentionally not part of `v0.2`:

- generics
- tagged enums with payloads
- `match`
- selective imports
- methods
