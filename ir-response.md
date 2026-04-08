Absolutely. The typed IR is the heart of Crustacean.

If Crustacean is meant to compile cleanly into Go, C#, and TypeScript, then the source language can stay English-like, but the IR must be:

- small
- formal
- fully typed
- language-neutral
- easy to lower into target backends
- restrictive enough to preserve semantics

I’ll design a Crustacean v0.2 typed IR that supports:

- records
- enums
- tagged unions
- type aliases
- generics
- functions
- methods
- local inference after type checking
- immutable-by-default variables
- control flow
- option/result modeling
- exhaustive match lowering

Crustacean v0.2 Typed IR Design

1. IR goals

The IR should:

- erase English-like syntax details
- preserve all semantic meaning
- represent fully resolved names
- represent fully known types
- make backend generation straightforward
- support later optimization passes

The IR should not:

- preserve comments
- preserve formatting
- preserve ambiguous source-level sugar
- depend on any specific target language

2. Compiler pipeline

Recommended pipeline:

1. Parse Crustacean source into CST
2. Build source AST
3. Resolve names and modules
4. Type-check source AST
5. Lower into Typed IR
6. Run IR validation
7. Optionally run normalization/optimization
8. Generate target code

Important:
The IR should only exist after type checking.
That means every expression and symbol in the IR has a resolved type.

3. Core design decision: two-level internal model

I recommend two related IR layers:

- HIR: High-level typed IR
- MIR: Lowered portable IR

Why:

- HIR keeps constructs like `match`, record copy, methods
- MIR lowers them to more explicit control flow and data operations

For example:
- source `match` stays in HIR
- later lowers to nested branching or switch-like logic in MIR

For your compiler MVP, you can start with one typed IR.
But structurally, design it so it can be lowered further.

In this document I’ll define the main typed IR in a way that works as HIR and can be normalized toward MIR.

4. Top-level IR structure

A Crustacean IR package consists of modules.

4.1 Module

```text
IrModule
- id: ModuleId
- name: QualifiedName
- imports: list of IrImport
- typeDecls: list of IrTypeDecl
- functions: list of IrFunction
- methods: list of IrMethod
```

4.2 Import

```text
IrImport
- moduleName: QualifiedName
- importedSymbols: optional list of SymbolId
```

For early versions, imports may already be resolved before IR, so imports are mostly metadata.

5. Symbol and identity model

Everything in the IR should use stable IDs, not raw strings, for internal references.

5.1 Symbol IDs

```text
ModuleId
TypeId
FunctionId
MethodId
LocalId
FieldId
VariantId
TypeParameterId
```

5.2 Names

Keep display names for codegen and diagnostics:

```text
Name
QualifiedName
```

Every declaration should have both:
- stable internal ID
- human-readable name

6. IR type system

The typed IR type model is the most important piece.

6.1 Base type form

```text
IrType =
    IrPrimitiveType
  | IrNamedType
  | IrTypeParameterRef
  | IrListType
  | IrMapType
  | IrOptionalType
  | IrResultType
  | IrFunctionType
```

6.2 Primitive types

```text
IrPrimitiveType =
  Integer
  Decimal
  Boolean
  Text
  Nothing
```

6.3 Named types

A named type refers to:

- record
- enum
- union
- alias-expanded type identity if aliases remain visible
- possibly intrinsic library type later

```text
IrNamedType
- typeId: TypeId
- typeArgs: list of IrType
```

Example:
- `box of integer`
- `result of text or authError` may remain as a distinct structural type or intrinsic generic type

6.4 Type parameter references

```text
IrTypeParameterRef
- typeParamId: TypeParameterId
```

6.5 Collection and wrapper types

```text
IrListType
- itemType: IrType

IrMapType
- keyType: IrType
- valueType: IrType

IrOptionalType
- innerType: IrType

IrResultType
- okType: IrType
- errorType: IrType
```

6.6 Function type

Useful for built-ins and possible future first-class functions:

```text
IrFunctionType
- parameterTypes: list of IrType
- returnType: IrType
```

Even if v0.2 does not support lambdas, the compiler benefits from this model.

7. Type declarations in IR

Top-level type declarations:

```text
IrTypeDecl =
    IrRecordDecl
  | IrEnumDecl
  | IrUnionDecl
  | IrAliasDecl
```

7.1 Record declaration

```text
IrRecordDecl
- id: TypeId
- name: Name
- exported: boolean
- typeParameters: list of IrTypeParameterDecl
- fields: list of IrFieldDecl
```

Field:

```text
IrFieldDecl
- id: FieldId
- name: Name
- type: IrType
```

7.2 Enum declaration

```text
IrEnumDecl
- id: TypeId
- name: Name
- exported: boolean
- values: list of IrEnumValueDecl
```

Enum value:

```text
IrEnumValueDecl
- id: VariantId
- name: Name
```

7.3 Union declaration

A tagged union is a named type with variants.

```text
IrUnionDecl
- id: TypeId
- name: Name
- exported: boolean
- typeParameters: list of IrTypeParameterDecl
- variants: list of IrUnionVariantDecl
```

Variant:

```text
IrUnionVariantDecl
- id: VariantId
- name: Name
- fields: list of IrFieldDecl
```

7.4 Alias declaration

```text
IrAliasDecl
- id: TypeId
- name: Name
- exported: boolean
- typeParameters: list of IrTypeParameterDecl
- targetType: IrType
```

Important design choice:
Aliases can be preserved for diagnostics and codegen naming, but type checking should compare their expanded meaning unless you later add nominal aliases.

8. Type parameter declarations

```text
IrTypeParameterDecl
- id: TypeParameterId
- name: Name
```

No constraints in v0.2.

9. Functions and methods

9.1 Function declaration

```text
IrFunction
- id: FunctionId
- name: Name
- exported: boolean
- typeParameters: list of IrTypeParameterDecl
- parameters: list of IrParameter
- returnType: IrType
- body: IrBlock
```

Parameter:

```text
IrParameter
- id: LocalId
- name: Name
- type: IrType
```

9.2 Method declaration

Methods are best represented explicitly, not merely desugared immediately.

```text
IrMethod
- id: MethodId
- name: Name
- exported: boolean
- typeParameters: list of IrTypeParameterDecl
- receiverType: IrType
- selfParam: IrParameter
- parameters: list of IrParameter
- returnType: IrType
- body: IrBlock
```

Later lowering can desugar method calls to function calls.

10. Statements in IR

Statement forms:

```text
IrStmt =
    IrLocalDeclStmt
  | IrAssignStmt
  | IrIfStmt
  | IrWhileStmt
  | IrForEachStmt
  | IrMatchStmt
  | IrReturnStmt
  | IrExprStmt
```

10.1 Local declaration

```text
IrLocalDeclStmt
- local: IrLocal
- initializer: IrExpr
```

Local:

```text
IrLocal
- id: LocalId
- name: Name
- type: IrType
- mutable: boolean
```

Note:
Even if source used inferred typing, IR always stores the resolved type.

10.2 Assignment

```text
IrAssignStmt
- target: IrLValue
- value: IrExpr
```

In v0.2, assignment target is usually a local variable only.

```text
IrLValue =
    IrLocalRefLValue
```

I strongly recommend not allowing arbitrary field assignment in IR for v0.2 because source records are immutable.

10.3 If statement

```text
IrIfStmt
- condition: IrExpr
- thenBlock: IrBlock
- elseBlock: optional IrBlock
```

10.4 While statement

```text
IrWhileStmt
- condition: IrExpr
- body: IrBlock
```

10.5 For-each statement

This should be explicit but target-neutral.

```text
IrForEachStmt
- itemLocal: IrLocal
- iterable: IrExpr
- body: IrBlock
```

Later codegen decides how to implement this in Go/C#/TS.

10.6 Match statement

Keep it explicit in HIR.

```text
IrMatchStmt
- subject: IrExpr
- subjectType: IrType
- cases: list of IrMatchCase
- elseBlock: optional IrBlock
```

Case:

```text
IrMatchCase
- pattern: IrPattern
- body: IrBlock
```

10.7 Return

```text
IrReturnStmt
- value: optional IrExpr
```

10.8 Expression statement

```text
IrExprStmt
- expr: IrExpr
```

Validator rule:
Expression statements should only be allowed for expressions whose result is ignored safely, usually function/method calls returning `nothing`.

11. Expressions in IR

Every expression carries a type.

```text
IrExpr
- kind: IrExprKind
- type: IrType
```

Kinds:

```text
IrExprKind =
    IrLiteralExpr
  | IrLocalRefExpr
  | IrFunctionRefExpr
  | IrMethodRefExpr
  | IrCallExpr
  | IrMethodCallExpr
  | IrUnaryExpr
  | IrBinaryExpr
  | IrFieldAccessExpr
  | IrListExpr
  | IrMapExpr
  | IrRecordConstructExpr
  | IrRecordCopyExpr
  | IrEnumValueExpr
  | IrUnionConstructExpr
  | IrSomeExpr
  | IrNoneExpr
  | IrOkExpr
  | IrErrorExpr
  | IrIndexExpr
  | IrIntrinsicExpr
```

A note on references:
- you may not need `IrFunctionRefExpr` in v0.2 unless functions become first-class
- but it can still help internally

12. Literal expressions

```text
IrLiteralExpr =
    IrIntegerLiteral
  | IrDecimalLiteral
  | IrBooleanLiteral
  | IrTextLiteral
  | IrNothingLiteral
```

Usually `nothing` is not a literal in source, but IR may use it internally.

13. Local reference

```text
IrLocalRefExpr
- localId: LocalId
```

14. Calls

14.1 Function call

```text
IrCallExpr
- functionId: FunctionId
- typeArgs: list of IrType
- arguments: list of IrExpr
```

14.2 Method call

```text
IrMethodCallExpr
- methodId: MethodId
- typeArgs: list of IrType
- receiver: IrExpr
- arguments: list of IrExpr
```

Later lowering may convert this into a function-style call with receiver as first argument.

15. Unary and binary expressions

15.1 Unary

```text
IrUnaryExpr
- op: IrUnaryOp
- operand: IrExpr
```

Ops:

```text
Negate
Not
```

15.2 Binary

```text
IrBinaryExpr
- op: IrBinaryOp
- left: IrExpr
- right: IrExpr
```

Ops:

```text
Add
Subtract
Multiply
Divide
Equal
NotEqual
LessThan
LessThanOrEqual
GreaterThan
GreaterThanOrEqual
And
Or
```

Type checking has already validated operator legality.

16. Field access

```text
IrFieldAccessExpr
- base: IrExpr
- fieldId: FieldId
```

The result type is the field’s declared type, substituted for generic arguments if necessary.

17. Lists and maps

17.1 List literal

```text
IrListExpr
- items: list of IrExpr
- itemType: IrType
```

17.2 Map literal

```text
IrMapExpr
- entries: list of IrMapEntry
- keyType: IrType
- valueType: IrType
```

Entry:

```text
IrMapEntry
- key: IrExpr
- value: IrExpr
```

18. Record construction and copy

18.1 Record construction

```text
IrRecordConstructExpr
- recordType: IrNamedType
- fieldValues: list of IrFieldInit
```

Field init:

```text
IrFieldInit
- fieldId: FieldId
- value: IrExpr
```

18.2 Record copy/update

```text
IrRecordCopyExpr
- source: IrExpr
- fieldOverrides: list of IrFieldInit
```

Important:
This is excellent to preserve in HIR.
In MIR or backend lowering:
- Go/C# may emit explicit full reconstruction
- TypeScript may emit object spread or explicit reconstruction depending on semantics

19. Enum values

```text
IrEnumValueExpr
- enumTypeId: TypeId
- valueId: VariantId
```

20. Union construction

```text
IrUnionConstructExpr
- unionType: IrNamedType
- variantId: VariantId
- fieldValues: list of IrFieldInit
```

This is one of the most important IR nodes for portable sum types.

21. Optional and result expressions

21.1 Some

```text
IrSomeExpr
- value: IrExpr
```

21.2 None

```text
IrNoneExpr
- innerType: IrType
```

21.3 Ok

```text
IrOkExpr
- value: IrExpr
- errorType: IrType
```

21.4 Error

```text
IrErrorExpr
- value: IrExpr
- okType: IrType
```

These explicit nodes are useful because:
- they preserve semantic intent
- backends can choose the best representation

22. Indexing

Raw indexing is tricky for portability.

I recommend that by typed IR stage, unsafe indexing syntax be normalized into intrinsic/library operations wherever possible.

Option A: preserve raw index node

```text
IrIndexExpr
- target: IrExpr
- index: IrExpr
```

Option B, better:
Lower to `IrIntrinsicExpr` or `IrCallExpr` for `get`.

I recommend:
- keep `IrIndexExpr` only for source fidelity during early lowering
- normalize it before backend generation

23. Intrinsics

Backends often need common operations that are conceptually built-in.

```text
IrIntrinsicExpr
- intrinsic: IrIntrinsicOp
- typeArgs: list of IrType
- arguments: list of IrExpr
- resultType: IrType
```

Examples:

```text
Length
Append
GetList
GetMap
ContainsText
ToText
```

This is better than pretending every built-in is a user function, because:

- it preserves portable semantics
- backends can map to idiomatic target code
- optimizer can treat them specially

24. Patterns for match

Patterns should be explicitly typed and already validated.

```text
IrPattern =
    IrEnumPattern
  | IrUnionVariantPattern
  | IrSomePattern
  | IrNonePattern
  | IrOkPattern
  | IrErrorPattern
```

24.1 Enum pattern

```text
IrEnumPattern
- valueId: VariantId
```

24.2 Union variant pattern

```text
IrUnionVariantPattern
- variantId: VariantId
- bindingLocal: optional IrLocal
```

If source says:

```text
case success as value
```

Then `bindingLocal` refers to a local of the specific variant payload record shape or variant view.

Important design choice:
How should bound union case values be typed?

Best choice:
When matching a variant, the bound variable has a synthetic record-like variant payload type.

Example:
If variant is:

```text
success with
    receiptId as text
```

Then `value` in `case success as value` acts like a record with field `receiptId`.

Implementation options:
1. create a synthetic type per variant
2. use special pattern binding metadata
3. lower immediately into field-specific bindings

I recommend option 1 internally:
- every union variant gets an implicit payload record shape type
- makes field access consistent

24.3 Some/None

```text
IrSomePattern
- bindingLocal: LocalId

IrNonePattern
```

24.4 Ok/Error

```text
IrOkPattern
- bindingLocal: LocalId

IrErrorPattern
- bindingLocal: LocalId
```

25. Blocks

```text
IrBlock
- statements: list of IrStmt
```

A block does not need its own symbol table in IR if locals already use resolved IDs, but compiler internals may still keep scope info separately.

26. Generic substitution model

A crucial IR requirement is instantiation.

When a generic type or function is referenced, the IR must preserve:

- declaration identity
- chosen type arguments

Example:

```text
identity(42)
```

After inference, the IR call becomes:

```text
IrCallExpr
- functionId: identity
- typeArgs: [Integer]
- arguments: [42]
- type: Integer
```

This makes codegen deterministic.

27. HIR validation rules

Before backend lowering, validate:

- every local has exactly one declared type
- every expression has a type
- every branch in non-`nothing` functions returns
- assignments target mutable locals only
- match cases are exhaustive or have else
- pattern kinds match subject type
- union constructors use valid variant fields
- record constructors initialize all required fields exactly once
- type argument counts are correct
- method receiver types are valid

28. Lowering HIR to a more portable MIR

Some HIR constructs are convenient but not ideal for direct backend emission.

Recommended lowering:

28.1 Methods

Lower:

```text
receiver.fullName()
```

to:

```text
fullName(receiver)
```

with a backend-specific method facade if you want one.

28.2 Match

Lower `IrMatchStmt` into:

- nested `if` comparisons for option/result/enum
- switch-like structures if backend supports them
- type-tag checks for unions

28.3 Record copy

Lower:

```text
copy value with
    active = true
```

into explicit full construction using known field reads.

28.4 Intrinsics

Lower into target runtime/helper calls as needed.

29. Recommended runtime representation choices

To keep semantics consistent, define canonical runtime shapes conceptually.

29.1 Record runtime shape

Plain product type with named fields.

29.2 Enum runtime shape

Logical named constant.
Target mappings:
- Go: custom type + const
- C#: enum
- TS: string union or enum

29.3 Union runtime shape

Canonical conceptual shape:

```text
{
  tag: "success",
  fields: { receiptId: "..." }
}
```

Target-specific representations may vary, but this mental model is useful.

29.4 Optional runtime shape

Conceptual form:

```text
some(value)
none
```

Target mapping:
- Go: custom option struct likely safest
- C#: custom Option<T> safest
- TS: discriminated union safest

29.5 Result runtime shape

Conceptual form:

```text
ok(value)
error(value)
```

Again, discriminated union / custom generic struct works best.

30. Backend mapping rules from IR

30.1 Go

Records:
- `IrRecordDecl` -> `struct`

Enums:
- named type + const block

Unions:
- interface-like pattern or tagged struct hierarchy, but simplest portable form is tagged struct:
  - discriminator field
  - payload fields or nested structs

Option/result:
- custom generic structs if using modern Go generics
- otherwise manually emitted wrapper types

Methods:
- either true Go methods or free functions
- I recommend free functions first for simplicity

30.2 C#

Records:
- `record`

Enums:
- native enum

Unions:
- abstract base + derived records, or discriminated-union-style generated records
- if simplicity matters, generate a tagged record with enum tag and nullable payload fields
- better yet, generated nested record variants if you want strong ergonomics

Option/result:
- generated generic records / structs

Methods:
- static methods or extension-like style
- simplest is static methods on generated module class

30.3 TypeScript

Records:
- object type aliases

Enums:
- string union recommended

Unions:
- discriminated union objects with `tag`

Option/result:
- discriminated unions

Methods:
- free functions, or namespace helper functions
- method syntax can be simulated only if emitting classes, but that may distort semantics
- recommend lowering methods to functions

31. Example: source to typed IR

Source:

```text
module examples.people

export define person as record with
    firstName as text
    lastName as text
end

export define method fullName for person
    parameter self as person
    returns text
begin
    return self.firstName + " " + self.lastName
end
```

Typed IR sketch:

```text
IrModule(name = examples.people)
  typeDecls:
    IrRecordDecl(
      id = Person,
      name = "person",
      exported = true,
      typeParameters = [],
      fields = [
        Field(firstName, Text),
        Field(lastName, Text)
      ]
    )

  methods:
    IrMethod(
      id = FullName,
      name = "fullName",
      exported = true,
      typeParameters = [],
      receiverType = NamedType(Person, []),
      selfParam = Param(self, NamedType(Person, [])),
      parameters = [],
      returnType = Text,
      body = Block([
        Return(
          Binary(
            Add,
            Binary(
              Add,
              FieldAccess(LocalRef(self), firstName),
              TextLiteral(" ")
            ),
            FieldAccess(LocalRef(self), lastName)
          )
        )
      ])
    )
```

32. Example: union match in IR

Source:

```text
match result begin
    case success as value begin
        return value.receiptId
    end
    case declined as value begin
        return value.reason
    end
end
```

HIR:

```text
IrMatchStmt(
  subject = LocalRef(result),
  subjectType = NamedType(PaymentResult, []),
  cases = [
    Case(
      pattern = UnionVariantPattern(
        variantId = Success,
        bindingLocal = successValue
      ),
      body = Block([
        Return(FieldAccess(LocalRef(successValue), receiptId))
      ])
    ),
    Case(
      pattern = UnionVariantPattern(
        variantId = Declined,
        bindingLocal = declinedValue
      ),
      body = Block([
        Return(FieldAccess(LocalRef(declinedValue), reason))
      ])
    )
  ]
)
```

33. Normalization recommendations

To simplify backends, normalize the HIR before emission.

Recommended normalization passes:

- desugar method calls to function calls
- desugar record copy to explicit record construction
- lower `match` to if/switch form
- rewrite source indexing to safe intrinsic calls
- monomorphize generics for backends that prefer concrete instantiations, or preserve generics for those that support them

34. Monomorphization vs generic preservation

This is an important IR/backend question.

Two strategies:

A. Preserve generics into target language
- good for Go/C#/TypeScript
- less code duplication
- cleaner output

B. Monomorphize
- instantiate concrete versions like `identity_integer`
- useful for simpler backends or languages with weak generics

Recommendation:
Keep generics in IR.
Let each backend choose:
- preserve generics where supported
- monomorphize only when necessary

35. Alias handling in IR

Aliases should probably survive into HIR for diagnostics, but be easy to expand.

Recommended model:

```text
IrAliasDecl
- id
- name
- targetType
```

And all type comparisons use canonical expanded form, while codegen can choose whether to preserve alias names.

36. Minimal JSON-like schema for the IR

If you want the IR serializable, here is a good conceptual shape.

```text
{
  "module": "examples.people",
  "types": [
    {
      "kind": "record",
      "id": "Person",
      "name": "person",
      "exported": true,
      "typeParameters": [],
      "fields": [
        { "id": "FirstName", "name": "firstName", "type": "Text" },
        { "id": "LastName", "name": "lastName", "type": "Text" }
      ]
    }
  ],
  "methods": [
    {
      "id": "FullName",
      "name": "fullName",
      "receiverType": { "kind": "named", "typeId": "Person", "typeArgs": [] },
      "selfParam": {
        "id": "self",
        "name": "self",
        "type": { "kind": "named", "typeId": "Person", "typeArgs": [] }
      },
      "parameters": [],
      "returnType": "Text",
      "body": {
        "statements": [
          {
            "kind": "return",
            "value": {
              "kind": "binary",
              "op": "Add",
              "type": "Text",
              "left": {
                "kind": "binary",
                "op": "Add",
                "type": "Text",
                "left": {
                  "kind": "fieldAccess",
                  "type": "Text",
                  "base": {
                    "kind": "localRef",
                    "type": {
                      "kind": "named",
                      "typeId": "Person",
                      "typeArgs": []
                    },
                    "localId": "self"
                  },
                  "fieldId": "FirstName"
                },
                "right": {
                  "kind": "textLiteral",
                  "type": "Text",
                  "value": " "
                }
              },
              "right": {
                "kind": "fieldAccess",
                "type": "Text",
                "base": {
                  "kind": "localRef",
                  "type": {
                    "kind": "named",
                    "typeId": "Person",
                    "typeArgs": []
                  },
                  "localId": "self"
                },
                "fieldId": "LastName"
              }
            }
          }
        ]
      }
    }
  ]
}
```

37. Recommended implementation language for the compiler

For building Crustacean, I’d suggest either:

- TypeScript for fast iteration and easy AST tooling
- Go for performance and self-hosting aspirations later

For a transpiler with multiple backends, TypeScript is especially pleasant early on.

38. Suggested TypeScript IR types

Here is a clean starting point.

```ts
type PrimitiveType =
    | "integer"
    | "decimal"
    | "boolean"
    | "text"
    | "nothing";

type IrType =
    | { kind: "primitive"; name: PrimitiveType }
    | { kind: "named"; typeId: string; typeArgs: IrType[] }
    | { kind: "typeParam"; typeParamId: string }
    | { kind: "list"; itemType: IrType }
    | { kind: "map"; keyType: IrType; valueType: IrType }
    | { kind: "optional"; innerType: IrType }
    | { kind: "result"; okType: IrType; errorType: IrType }
    | { kind: "function"; parameterTypes: IrType[]; returnType: IrType };

type IrFieldDecl = {
    id: string;
    name: string;
    type: IrType;
};

type IrTypeParameterDecl = {
    id: string;
    name: string;
};

type IrRecordDecl = {
    kind: "record";
    id: string;
    name: string;
    exported: boolean;
    typeParameters: IrTypeParameterDecl[];
    fields: IrFieldDecl[];
};

type IrEnumValueDecl = {
    id: string;
    name: string;
};

type IrEnumDecl = {
    kind: "enum";
    id: string;
    name: string;
    exported: boolean;
    values: IrEnumValueDecl[];
};

type IrUnionVariantDecl = {
    id: string;
    name: string;
    fields: IrFieldDecl[];
};

type IrUnionDecl = {
    kind: "union";
    id: string;
    name: string;
    exported: boolean;
    typeParameters: IrTypeParameterDecl[];
    variants: IrUnionVariantDecl[];
};

type IrAliasDecl = {
    kind: "alias";
    id: string;
    name: string;
    exported: boolean;
    typeParameters: IrTypeParameterDecl[];
    targetType: IrType;
};

type IrTypeDecl = IrRecordDecl | IrEnumDecl | IrUnionDecl | IrAliasDecl;
```

And expressions/statements:

```ts
type IrLocal = {
    id: string;
    name: string;
    type: IrType;
    mutable: boolean;
};

type IrParameter = {
    id: string;
    name: string;
    type: IrType;
};

type IrExpr =
    | {
          kind: "integerLiteral";
          type: IrType;
          value: number;
      }
    | {
          kind: "decimalLiteral";
          type: IrType;
          value: number;
      }
    | {
          kind: "booleanLiteral";
          type: IrType;
          value: boolean;
      }
    | {
          kind: "textLiteral";
          type: IrType;
          value: string;
      }
    | {
          kind: "localRef";
          type: IrType;
          localId: string;
      }
    | {
          kind: "call";
          type: IrType;
          functionId: string;
          typeArgs: IrType[];
          arguments: IrExpr[];
      }
    | {
          kind: "methodCall";
          type: IrType;
          methodId: string;
          typeArgs: IrType[];
          receiver: IrExpr;
          arguments: IrExpr[];
      }
    | {
          kind: "unary";
          type: IrType;
          op: "negate" | "not";
          operand: IrExpr;
      }
    | {
          kind: "binary";
          type: IrType;
          op:
              | "add"
              | "subtract"
              | "multiply"
              | "divide"
              | "equal"
              | "notEqual"
              | "lessThan"
              | "lessThanOrEqual"
              | "greaterThan"
              | "greaterThanOrEqual"
              | "and"
              | "or";
          left: IrExpr;
          right: IrExpr;
      }
    | {
          kind: "fieldAccess";
          type: IrType;
          base: IrExpr;
          fieldId: string;
      }
    | {
          kind: "recordConstruct";
          type: IrType;
          recordTypeId: string;
          typeArgs: IrType[];
          fieldValues: { fieldId: string; value: IrExpr }[];
      }
    | {
          kind: "recordCopy";
          type: IrType;
          source: IrExpr;
          fieldOverrides: { fieldId: string; value: IrExpr }[];
      }
    | {
          kind: "enumValue";
          type: IrType;
          enumTypeId: string;
          valueId: string;
      }
    | {
          kind: "unionConstruct";
          type: IrType;
          unionTypeId: string;
          typeArgs: IrType[];
          variantId: string;
          fieldValues: { fieldId: string; value: IrExpr }[];
      }
    | {
          kind: "some";
          type: IrType;
          value: IrExpr;
      }
    | {
          kind: "none";
          type: IrType;
          innerType: IrType;
      }
    | {
          kind: "ok";
          type: IrType;
          value: IrExpr;
          errorType: IrType;
      }
    | {
          kind: "error";
          type: IrType;
          value: IrExpr;
          okType: IrType;
      }
    | {
          kind: "list";
          type: IrType;
          itemType: IrType;
          items: IrExpr[];
      }
    | {
          kind: "map";
          type: IrType;
          keyType: IrType;
          valueType: IrType;
          entries: { key: IrExpr; value: IrExpr }[];
      }
    | {
          kind: "intrinsic";
          type: IrType;
          op:
              | "length"
              | "append"
              | "getList"
              | "getMap"
              | "containsText"
              | "toText";
          typeArgs: IrType[];
          arguments: IrExpr[];
      };
```

39. Suggested statement types in TypeScript

```ts
type IrStmt =
    | {
          kind: "localDecl";
          local: IrLocal;
          initializer: IrExpr;
      }
    | {
          kind: "assign";
          localId: string;
          value: IrExpr;
      }
    | {
          kind: "if";
          condition: IrExpr;
          thenBlock: IrBlock;
          elseBlock?: IrBlock;
      }
    | {
          kind: "while";
          condition: IrExpr;
          body: IrBlock;
      }
    | {
          kind: "forEach";
          itemLocal: IrLocal;
          iterable: IrExpr;
          body: IrBlock;
      }
    | {
          kind: "match";
          subject: IrExpr;
          subjectType: IrType;
          cases: IrMatchCase[];
          elseBlock?: IrBlock;
      }
    | {
          kind: "return";
          value?: IrExpr;
      }
    | {
          kind: "expr";
          expr: IrExpr;
      };

type IrBlock = {
    statements: IrStmt[];
};

type IrPattern =
    | { kind: "enum"; valueId: string }
    | { kind: "union"; variantId: string; bindingLocal?: IrLocal }
    | { kind: "some"; bindingLocal: IrLocal }
    | { kind: "none" }
    | { kind: "ok"; bindingLocal: IrLocal }
    | { kind: "error"; bindingLocal: IrLocal };

type IrMatchCase = {
    pattern: IrPattern;
    body: IrBlock;
};
```

40. Final recommendations

If you are serious about Crustacean as a real transpiled language, I would make these decisions now:

- keep source syntax English-like
- keep IR fully typed and boring
- preserve unions/options/results explicitly in IR
- preserve generics in IR
- normalize methods and record copy before backend emission
- treat built-ins as intrinsics, not magical ad hoc functions
- require exhaustive match analysis before codegen

That combination will make the language much easier to maintain.

Best next step from here

I can now do one of these:

1. design the backend lowering rules from this IR into Go/C#/TypeScript
2. write the normalization passes from source AST to HIR to MIR
3. generate a TypeScript code skeleton for the IR data structures and compiler pipeline
4. design the runtime representation for option/result/union types
5. show a full worked example from Crustacean source -> typed IR -> Go/C#/TS

The most useful next step is probably:
“Show a full worked example from Crustacean source to typed IR to generated TypeScript, Go, and C#.”