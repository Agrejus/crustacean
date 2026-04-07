Crustacean v0.2 Specification

1. Language goals

Crustacean is a statically typed, English-structured programming language designed to be:

- easy for humans to read
- easy for LLMs to generate
- easy for compilers to parse
- portable across multiple target languages

Crustacean is not freeform English. It is a formal programming language that uses English-like keywords and declaration patterns.

Design principles:

- one obvious way to write code
- explicit blocks with `begin` and `end`
- explicit types
- immutable by default
- no null
- no implicit type coercion
- deterministic semantics
- target-neutral constructs only

2. Lexical structure

2.1 Case sensitivity

Crustacean is case-sensitive.

Recommended style:

- modules: lowercase dotted names
- types: lowercase in source for simplicity
- functions: lowerCamelCase
- variables: lowerCamelCase
- enum values: lowercase

Examples:

```text
module billing.core
define invoice as record with
define function totalAmount
let itemCount as integer = 3
```

2.2 Whitespace

Whitespace is insignificant except as a separator.
Newlines are not semantically required, but canonical formatting uses one declaration per line.

2.3 Comments

Single-line comments:

```text
note this is a comment
```

Block comments are not included in v0.1.

2.4 Identifiers

Identifiers must:

- start with a letter
- continue with letters, digits, or `_`
- not be reserved keywords

Valid:

```text
user
user_id
totalAmount
x1
```

Invalid:

```text
1user
define
return
```

2.5 Literals

Integer:

```text
0
1
42
-7
```

Decimal:

```text
0.0
3.14
-12.5
```

Boolean:

```text
true
false
```

Text:

```text
"hello"
"Crustacean"
"line with spaces"
```

v0.1 does not define escape syntax beyond basic quoted text; implementations may support standard escapes.

3. Reserved keywords

```text
module
use
export
define
as
record
enum
with
function
given
and
return
begin
end
let
mutable
set
if
then
else
for
each
in
do
while
true
false
list
map
to
optional
result
of
or
nothing
some
none
ok
error
note
```

4. Program structure

A source file consists of:

- optional module declaration
- zero or more use declarations
- zero or more type definitions
- zero or more function definitions

Example:

```text
module people.core

use common.text

define person as record with
    name as text
    age as integer
end

export define function isAdult
    given value as person
    return boolean
begin
    return value.age >= 18
end
```

5. Types

5.1 Primitive types

Crustacean v0.1 defines these primitive types:

- `integer`
- `decimal`
- `boolean`
- `text`
- `nothing`

Notes:

- `integer` is an abstract whole-number type
- `decimal` is an abstract fractional-number type
- `nothing` is used for functions that return no value

5.2 Composite types

List type:

```text
list of integer
list of text
list of person
```

Map type:

```text
map of text to integer
map of text to person
```

Optional type:

```text
optional text
optional person
```

Result type:

```text
result of integer or text
result of user or authError
```

5.3 Named types

Named types are introduced with `define`.

Record:

```text
define person as record with
    name as text
    age as integer
end
```

Enum:

```text
define status as enum with
    pending
    paid
    cancelled
end
```

5.4 Type aliases

`v0.2` adds transparent type aliases.

Syntax:

```text
define userId as alias of integer
define scoreMap as alias of map of text to integer
```

Rules:

- alias names must be unique
- alias targets must be valid types
- alias cycles are compile-time errors
- aliases are transparent for type checking in `v0.2`

6. Type system rules

6.1 Static typing

Every expression has a known type at compile time.

6.2 Variable declarations

Variables must be declared before use.

A variable declaration may be explicit:

```text
let count as integer = 0
let name as text = "Ada"
```

Or locally inferred:

```text
let count = 0
let label = "Ada"
```

Rules:

- local inference is allowed only for `let` declarations with an initializer
- function parameters, return types, and record fields remain explicit
- `let value = []` requires contextual typing
- `let value = {}` requires contextual typing
- inferred type is exactly the compile-time type of the initializer

6.3 Assignment

Assignment requires exact type compatibility.

```text
let age as integer = 42
set age = 50
```

Invalid:

```text
set age = "old"
```

6.4 Numeric conversion

There are no implicit numeric conversions.

Invalid:

```text
let x as decimal = 4
```

Valid only with explicit conversion functions provided by the standard library later.

6.5 Nullability

There is no `null`.

Use:

- `optional T`
- `none`
- `some expression`

Example:

```text
let nickname as optional text = none
let firstName as optional text = some "Ada"
```

6.6 Results and errors

Use `result of T or E`.

Constructors:

- `ok expression`
- `error expression`

Example:

```text
define function divide
    given a as decimal
    and b as decimal
    return result of decimal or text
begin
    if b == 0.0 then
        return error "division by zero"
    end

    return ok (a / b)
end
```

6.7 Mutability

Variables are immutable by default.

Mutable variables must be declared with `mutable`.

```text
let mutable total as integer = 0
set total = total + 1
```

Attempting `set` on an immutable variable is a compile-time error.

6.8 Records

Record fields are immutable in v0.1.

To “change” a record, create a new record value.

7. Declarations

7.1 Module declaration

```text
module people.core
```

Only one module declaration is allowed per file.

7.2 Use declarations

```text
use common.text
use billing.money
use billing.money as money
```

Current language rules:

- `use` supports an optional module alias
- aliasing applies to module names, not individual symbols
- full module resolution remains conservative and implementation-specific for now

7.3 Record declarations

```text
define person as record with
    id as integer
    name as text
    active as boolean
end
```

Rules:

- field names must be unique
- field types must be valid

7.4 Enum declarations

```text
define status as enum with
    pending
    approved
    rejected
end
```

Rules:

- enum values must be unique
- enum values are identifiers, not strings

7.5 Function declarations

```text
define function add
    given left as integer
    and right as integer
    return integer
begin
    return left + right
end
```

Exported function:

```text
export define function add
    given left as integer
    and right as integer
    return integer
begin
    return left + right
end
```

Rules:

- parameter names must be unique
- return type is required
- function body must type-check
- all code paths must return a value unless return type is `nothing`

8. Statements

Current core statements are:

- variable declaration
- assignment
- if
- while
- for each
- return
- expression statement

8.1 Variable declaration

```text
let count as integer = 0
let mutable total as decimal = 0.0
let name = "Ada"
```

The inferred form is valid only when the initializer determines a single type.

8.2 Assignment

```text
set total = total + 5.0
```

8.3 If statement

```text
if age >= 18 then
    return true
else
    return false
end
```

Condition must be `boolean`.

8.4 While statement

```text
while count < 10 do
    set count = count + 1
end
```

Condition must be `boolean`.

8.5 For each statement

```text
for each item in items do
    process(item)
end
```

The loop variable is immutable inside the loop in v0.1.

8.6 Return statement

```text
return value
```

For `nothing` functions:

```text
return
```

8.7 Expression statement

Allowed only for function calls returning `nothing`.

```text
print(message)
```

9. Expressions

9.1 Expression forms

v0.1 expressions include:

- literals
- variable references
- parenthesized expressions
- binary operations
- unary operations
- function calls
- member access
- indexing
- record construction
- list construction
- map construction
- `some`, `none`
- `ok`, `error`

9.2 Operators

Arithmetic:

- `+`
- `-`
- `*`
- `/`

Comparison:

- `==`
- `!=`
- `<`
- `<=`
- `>`
- `>=`

Boolean:

- `and`
- `or`
- `not`

Operator precedence from highest to lowest:

1. member access, indexing, function call
2. unary `not`, unary `-`
3. `*`, `/`
4. `+`, `-`
5. `<`, `<=`, `>`, `>=`
6. `==`, `!=`
7. `and`
8. `or`

9.3 Function calls

```text
add(1, 2)
fullName(person)
```

9.4 Member access

```text
user.name
invoice.total
```

Only valid for record values.

9.5 Indexing

```text
items[0]
scores["alice"]
```

List indexing requires integer index.
Map indexing requires key type.

`v0.2` defines indexing as checked access:

- list indexing fails if the index is out of bounds
- map indexing fails if the key does not exist
- failure is deterministic

Safe access is available through `get(...)`:

```text
get(items, 0)
get(scores, "alice")
```

Signatures:

- `get(list of T, integer) -> optional T`
- `get(map of K to V, K) -> optional V`

9.6 Record construction

Record values are created using `type with` syntax:

```text
person with
    id = 1
    name = "Ada"
    active = true
```

All fields are required in v0.1 and must appear exactly once.

9.7 List construction

```text
[1, 2, 3]
["a", "b", "c"]
[]
```

Empty list literals require contextual typing.

9.8 Map construction

```text
{
    "a": 1,
    "b": 2
}
```

Empty map literals require contextual typing.

9.9 Optional construction

```text
some "hello"
none
```

9.10 Result construction

```text
ok 42
error "failed"
```

10. Standard library assumptions for `v0.2`

Crustacean includes a small built-in function set for portability.

Required built-ins:

- `length(value)` for list and text
- `append(list, item)` returns a new list
- `contains(text, text)` returns boolean
- `contains(list, item)` returns boolean
- `contains(map, key)` returns boolean
- `toText(value)` for primitive values
- `get(list, index)` returns `optional T`
- `get(map, key)` returns `optional V`
- `isSome(optionalValue)` returns boolean
- `isNone(optionalValue)` returns boolean
- `valueOr(optionalValue, fallback)` returns the inner value or fallback
- `isOk(resultValue)` returns boolean
- `isError(resultValue)` returns boolean

These can be implemented as compiler intrinsics or standard library functions.

11. Semantic rules

11.1 Equality

`==` and `!=` are valid for:

- primitives
- enums

Record/list/map equality is not required in v0.1.

11.2 Boolean conditions

`if` and `while` conditions must be boolean.
No truthy/falsy coercion.

Invalid:

```text
if count then
```

11.3 Return analysis

For any function returning non-`nothing`, every code path must return a value.

11.4 Shadowing

Local variables may not shadow parameters in the current core language.
This keeps generation simpler.

11.5 Overloading

Function overloading is not supported in v0.1.

11.6 Generics

Not supported in v0.1.

11.7 Exceptions

Not supported in v0.1.

11.8 Classes and inheritance

Not supported in v0.1.

12. Canonical formatting

A Crustacean formatter should normalize code to these rules:

- one declaration keyword group per line
- 4-space indentation
- `begin` and `end` on their own lines
- one field per line in records
- one enum value per line
- spaces around binary operators
- no trailing commas required

13. Grammar sketch in EBNF

This grammar is intentionally practical rather than mathematically exhaustive.

```text
program            = [moduleDecl] , {useDecl} , {topLevelDecl} ;

moduleDecl         = "module" , qualifiedIdentifier ;
useDecl            = "use" , qualifiedIdentifier , [ "as" , identifier ] ;

topLevelDecl       = typeDecl | functionDecl ;

typeDecl           = recordDecl | enumDecl | aliasDecl ;

aliasDecl          = "define" , identifier , "as" , "alias" , "of" , typeRef ;

recordDecl         = "define" , identifier , "as" , "record" , "with" ,
                     fieldDecl , {fieldDecl} , "end" ;

fieldDecl          = identifier , "as" , typeRef ;

enumDecl           = "define" , identifier , "as" , "enum" , "with" ,
                     enumValueDecl , {enumValueDecl} , "end" ;

enumValueDecl      = identifier ;

functionDecl       = ["export"] , "define" , "function" , identifier ,
                     parameterSection ,
                     "return" , typeRef ,
                     "begin" ,
                     {statement} ,
                     "end" ;

parameterSection   = "given" , parameterDecl , {"and" , parameterDecl} ;
parameterDecl      = identifier , "as" , typeRef ;

typeRef            = "integer"
                   | "decimal"
                   | "boolean"
                   | "text"
                   | "nothing"
                   | identifier
                   | "list" , "of" , typeRef
                   | "map" , "of" , typeRef , "to" , typeRef
                   | "optional" , typeRef
                   | "result" , "of" , typeRef , "or" , typeRef
                   | "(" , typeRef , ")" ;

statement          = letStmt
                   | setStmt
                   | ifStmt
                   | whileStmt
                   | forEachStmt
                   | returnStmt
                   | exprStmt ;

letStmt            = "let" , ["mutable"] , identifier ,
                     ( ("as" , typeRef , "=" , expression)
                     | ("=" , expression) ) ;

setStmt            = "set" , identifier , "=" , expression ;

ifStmt             = "if" , expression , "then" ,
                     {statement} ,
                     ["else" , {statement}] ,
                     "end" ;

whileStmt          = "while" , expression , "do" ,
                     {statement} ,
                     "end" ;

forEachStmt        = "for" , "each" , identifier , "in" , expression , "do" ,
                     {statement} ,
                     "end" ;

returnStmt         = "return" , [expression] ;

exprStmt           = expression ;

expression         = logicalOr ;

logicalOr          = logicalAnd , {"or" , logicalAnd} ;
logicalAnd         = equality , {"and" , equality} ;
equality           = comparison , {("==" | "!=") , comparison} ;
comparison         = additive , {("<" | "<=" | ">" | ">=") , additive} ;
additive           = multiplicative , {("+" | "-") , multiplicative} ;
multiplicative     = unary , {("*" | "/") , unary} ;
unary              = [ "not" | "-" ] , postfix ;
postfix            = primary ,
                     { callSuffix | memberSuffix | indexSuffix } ;

callSuffix         = "(" , [argumentList] , ")" ;
memberSuffix       = "." , identifier ;
indexSuffix        = "[" , expression , "]" ;

argumentList       = expression , { "," , expression } ;

primary            = literal
                   | identifier
                   | "(" , expression , ")"
                   | listLiteral
                   | mapLiteral
                   | recordLiteral
                   | optionalExpr
                   | resultExpr ;

literal            = integerLiteral
                   | decimalLiteral
                   | stringLiteral
                   | "true"
                   | "false" ;

listLiteral        = "[" , [expression , {"," , expression}] , "]" ;

mapLiteral         = "{" , [mapEntry , {"," , mapEntry}] , "}" ;
mapEntry           = expression , ":" , expression ;

recordLiteral      = identifier , "with" ,
                     recordFieldInit , {recordFieldInit} ;

recordFieldInit    = identifier , "=" , expression ;

optionalExpr       = "some" , expression
                   | "none" ;

resultExpr         = "ok" , expression
                   | "error" , expression ;

qualifiedIdentifier = identifier , {"." , identifier} ;
identifier         = letter , {letter | digit | "_"} ;
```

14. Recommended parser constraint

Although the grammar above allows `recordFieldInit` without line separators, implementations should require either:

- newline-separated field initializers, or
- commas between them

Recommended canonical form:

```text
person with
    id = 1
    name = "Ada"
    active = true
```

15. Code generation guidance

15.1 Go mapping

Suggested mappings:

- `integer` -> `int`
- `decimal` -> `float64`
- `boolean` -> `bool`
- `text` -> `string`
- record -> `struct`
- enum -> named type + constants
- `optional T` -> pointer or custom option type
- `result T or E` -> custom result type or idiomatic pair

15.2 C# mapping

Suggested mappings:

- `integer` -> `int`
- `decimal` -> `double` or `decimal`
- `boolean` -> `bool`
- `text` -> `string`
- record -> `record`
- enum -> `enum`
- `optional T` -> nullable/reference wrappers
- `result T or E` -> generic `Result<T, E>`

15.3 TypeScript mapping

Suggested mappings:

- `integer` -> `number`
- `decimal` -> `number`
- `boolean` -> `boolean`
- `text` -> `string`
- record -> `type`
- enum -> string union or enum
- `optional T` -> `T | undefined` or `Option<T>`
- `result T or E` -> discriminated union

For type safety, TypeScript is a better target than raw JavaScript.

16. Ten example programs

1. Hello world style function

```text
module examples.hello

export define function greeting
    given name as text
    return text
begin
    return "Hello, " + name
end
```

2. Add two integers

```text
module examples.math

export define function add
    given left as integer
    and right as integer
    return integer
begin
    return left + right
end
```

3. Absolute value

```text
module examples.math

export define function absoluteValue
    given value as integer
    return integer
begin
    if value < 0 then
        return -value
    end

    return value
end
```

4. Record and member access

```text
module examples.people

define person as record with
    firstName as text
    lastName as text
    age as integer
end

export define function fullName
    given value as person
    return text
begin
    return value.firstName + " " + value.lastName
end
```

5. Enum usage

```text
module examples.orders

define orderStatus as enum with
    pending
    paid
    cancelled
end

export define function isFinal
    given status as orderStatus
    return boolean
begin
    return status == paid or status == cancelled
end
```

6. Mutable accumulation with loop

```text
module examples.lists

export define function sumList
    given items as list of integer
    return integer
begin
    let mutable total as integer = 0

    for each item in items do
        set total = total + item
    end

    return total
end
```

7. While loop

```text
module examples.loops

export define function countUpTo
    given limit as integer
    return integer
begin
    let mutable count as integer = 0

    while count < limit do
        set count = count + 1
    end

    return count
end
```

8. Optional return

```text
module examples.option

export define function firstCharacter
    given value as text
    return optional text
begin
    if length(value) == 0 then
        return none
    end

    return some value[0]
end
```

Note:
For strict portability, string indexing may eventually become a library function rather than built-in syntax. This example is acceptable for v0.1 exploration but should be standardized carefully.

9. Result-based error handling

```text
module examples.result

export define function safeDivide
    given left as decimal
    and right as decimal
    return result of decimal or text
begin
    if right == 0.0 then
        return error "division by zero"
    end

    return ok (left / right)
end
```

10. Record construction

```text
module examples.records

define user as record with
    id as integer
    name as text
    active as boolean
end

export define function createUser
    given id as integer
    and name as text
    return user
begin
    return user with
        id = id
        name = name
        active = true
end
```

17. Suggested compiler phases for Crustacean v0.1

A compiler for Crustacean should proceed through these stages:

1. Lexer
2. Parser
3. AST construction
4. Name resolution
5. Type checking
6. Semantic validation
7. Lowering to typed IR
8. Backend code generation
9. Formatting/output

18. Suggested AST node set

Minimal AST node categories:

Top level:
- Program
- ModuleDecl
- UseDecl
- RecordDecl
- EnumDecl
- FunctionDecl

Types:
- PrimitiveType
- NamedType
- ListType
- MapType
- OptionalType
- ResultType

Statements:
- LetStmt
- SetStmt
- IfStmt
- WhileStmt
- ForEachStmt
- ReturnStmt
- ExprStmt

Expressions:
- LiteralExpr
- NameExpr
- BinaryExpr
- UnaryExpr
- CallExpr
- MemberExpr
- IndexExpr
- RecordLiteralExpr
- ListLiteralExpr
- MapLiteralExpr
- SomeExpr
- NoneExpr
- OkExpr
- ErrorExpr

19. Known current limitations

These are intentionally excluded:

- generics
- pattern matching
- methods on records
- classes
- inheritance
- interfaces
- exceptions
- async
- concurrency
- macros
- overloads
- destructuring
- lambdas
- exhaustive module/package spec

20. Recommended next versions

Current implemented `v0.2` step:

- local type inference for `let` with initializer only
- type aliases
- better collection APIs
- standard option/result helpers
- clearer index safety
- conservative import aliasing

The design goal of the current language remains ergonomic portability, not a new object model.
Keep parameters, return types, record fields, and top-level declarations explicit.

v0.3:
- generics for functions, records, enums, and aliases
- tagged enums with payloads
- pattern matching
- richer module system

The design goal for `v0.3` is reusable abstractions plus algebraic data handling.
Do not add methods unless they remain clearly better than free functions after generics and `match` exist.

v0.4:
- traits/interfaces
- constrained generics
- effect/error improvements
- optional reconsideration of methods if they improve readability and portability

21. Practical guidance for LLM prompting

If you want LLMs to write Crustacean reliably, define a generation contract like this:

- always include `module`
- use exactly one declaration form per concept
- every function must use `given`, `return`, `begin`, `end`
- keep types explicit at boundaries
- use inferred `let` only when the initializer type is obvious
- every branch must return explicitly when needed
- use record construction only with `type with`
- never invent keywords

Example system prompt for code generation:

```text
Write code only in Crustacean v0.2.
Use canonical formatting.
Keep parameter, return, record field, and top-level declaration types explicit.
Use inferred local `let` only when the initializer type is obvious.
Do not use unsupported features.
Use begin/end blocks explicitly.
```

22. Final recommended canonical sample

This is a strong “official style” example for the language:

```text
module app.auth

define user as record with
    id as integer
    email as text
    isAdmin as boolean
end

export define function canAccessAdminPanel
    given actor as user
    return boolean
begin
    return actor.isAdmin
end

export define function displayName
    given actor as user
    return text
begin
    return actor.email
end
```

If you want, next I can do one of these:

1. write a formal AST schema for Crustacean v0.1
2. design a typed IR for compiling Crustacean
3. generate a Tree-sitter or ANTLR grammar
4. show Crustacean compiled into Go, C#, and TypeScript
5. design Crustacean v0.2 with generics and pattern matching
6. build a small reference compiler skeleton in TypeScript

My recommendation:
next do the typed IR plus backend mapping rules, because that is what will make Crustacean truly transpile cleanly to Go/C#/TypeScript.