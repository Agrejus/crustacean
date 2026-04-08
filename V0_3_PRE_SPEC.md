# Crustacean `v0.3` Pre-Spec

This document is not a full final spec.
It exists to make `v0.3` implementable without drifting while `v0.2` is still being built.

`v0.3` is the release for:

- generics
- tagged enums with payloads
- pattern matching
- richer imports

Methods remain deferred unless they are still clearly needed after these features land.

## 1. Goals

`v0.3` should make Crustacean suitable for reusable libraries and richer domain modeling while preserving:

- readability
- LLM-friendly generation
- portable semantics
- straightforward typed lowering

## 2. Required Design Decisions Before Implementation

Do not implement `v0.3` features until these decisions are written and accepted:

1. generic syntax is uniform across functions, records, enums, and aliases
2. tagged enum payload shape is defined precisely
3. `match` exhaustiveness rules are defined
4. import improvements do not undermine determinism
5. HIR representation for generic symbols and `match` exists before parser work starts

## 3. Generics

### 3.1 Proposed syntax

Function:

```text
function first of T
    visibility private
    parameter items as list of T
    returns optional T
begin
    return get(items, 0)
end
```

Record:

```text
define box of T as record with
    value as T
end
```

Enum:

```text
define result of T and E as enum with
    ok T
    error E
end
```

Alias:

```text
define idList of T as alias of list of T
```

### 3.2 Constraints for first generic version

The first generic release should support:

- type parameters only at declaration sites
- explicit instantiation by the compiler after type checking
- no higher-kinded types
- no generic constraints yet
- no variance annotations

### 3.3 Open decisions

These still need to be resolved:

- use `of T and U` versus another separator form
- whether explicit generic call syntax is needed in source
- whether type argument inference at call sites is allowed in the first generic version

Recommendation:

- keep declaration-site generic syntax as `of T`
- allow call-site inference where unambiguous
- avoid explicit call-site type arguments in the first generic release if possible

## 4. Tagged Enums

### 4.1 Proposed syntax

```text
define authResult as enum with
    success user
    invalidPassword
    lockedOut text
end
```

This extends current plain enums by allowing variants to carry zero or one payload value in the initial version.

### 4.2 Initial restriction

For the first tagged-enum release:

- a variant may have zero payload values or exactly one payload value
- multiple named fields in a single variant are deferred

This keeps lowering simpler across all backends.

### 4.3 Type checking rules

The checker must enforce:

- variant names are unique
- payload types are valid
- qualified variant construction uses the declared variant shape

Examples:

```text
return authResult.success userValue
return authResult.invalidPassword
return authResult.lockedOut "too many attempts"
```

## 5. Pattern Matching

### 5.1 Proposed syntax

```text
match result
    when ok value then
        return value
    when error message then
        return 0
end
```

Tagged enum example:

```text
match auth
    when success user then
        return user.id
    when invalidPassword then
        return 0
    when lockedOut reason then
        return 0
end
```

### 5.2 Match scope

The first `match` version should support:

- matching `optional`
- matching `result`
- matching tagged enums

It should not yet support:

- nested destructuring
- list patterns
- record patterns
- guards

### 5.3 Exhaustiveness

Exhaustiveness must be a compile-time rule.

The compiler must reject:

- a `match` on `optional T` without both `some` and `none`
- a `match` on `result of T or E` without both `ok` and `error`
- a `match` on a tagged enum without all variants covered

### 5.4 Expression or statement

Recommendation:

- first implement `match` as a statement form
- consider expression-form `match` later

This lowers more easily and keeps parsing simpler.

## 6. Richer Imports

Potential syntax:

```text
use app.auth as auth
use app.math exposing add, subtract
```

Recommendation:

- if alias imports already land in `v0.2`, add `exposing` in `v0.3`
- keep imports same-project only until package management has a separate design

## 7. HIR Requirements

Before parser implementation begins, define HIR support for:

- generic type parameters
- instantiated generic types
- tagged enum variants with optional payload type
- `match` as a structured node in HIR
- a later lowering path from `match` to branch-based MIR or equivalent

## 8. Portability Requirements

`v0.3` features should only be accepted if the backend story is clear.

Generics:

- easy-tier backends must represent generic containers or monomorphized output cleanly
- medium-tier backends must not be boxed into a corner by early syntax choices

Tagged enums and `match`:

- backends must preserve exhaustive handling
- lowering must not require source-level exceptions
- payload representation must remain explicit

## 9. Recommended Implementation Order

When `v0.2` stabilizes, implement `v0.3` in this order:

1. generic type representation in HIR
2. parser support for declaration-site generics
3. checker support for generic declarations and uses
4. tagged enums with single payload
5. `match` checking and exhaustiveness
6. backend lowering for tagged enums and `match`
7. richer imports if still desired

## 10. Explicit Deferrals Beyond `v0.3`

Still defer:

- generic constraints
- traits/interfaces
- methods unless still justified
- multi-field enum payload variants
- pattern guards
- record and list destructuring
- effect tracking
