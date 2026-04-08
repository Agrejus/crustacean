Below is a practical Rust workspace layout and a set of core data types that scale from a small prototype to a real multi-backend compiler.

I’ll keep it opinionated and implementation-friendly.

1. High-level goals

Use Rust to get:

- strong modeling of AST/HIR/IR
- safe compiler passes
- fast CLI/compiler performance
- maintainable multi-crate architecture

Design principles:

- source AST is syntax-shaped
- HIR is typed and resolved
- IDs are used instead of deep cross-references
- spans are attached for diagnostics
- backends compile from normalized HIR/MIR, not raw AST

2. Recommended workspace layout

```text
crustacean/
├── Cargo.toml
├── rust-toolchain.toml
├── crates/
│   ├── crustc/
│   ├── crustacean_ast/
│   ├── crustacean_backend_csharp/
│   ├── crustacean_backend_go/
│   ├── crustacean_backend_ts/
│   ├── crustacean_diag/
│   ├── crustacean_hir/
│   ├── crustacean_intern/
│   ├── crustacean_lexer/
│   ├── crustacean_lowering/
│   ├── crustacean_parser/
│   ├── crustacean_resolver/
│   ├── crustacean_source/
│   ├── crustacean_types/
│   └── crustacean_utils/
└── examples/
    ├── hello.crs
    └── people.crs
```

3. What each crate does

3.1 `crustc`
The CLI binary.

Responsibilities:
- parse CLI args
- load files
- call compiler pipeline
- emit diagnostics
- write generated output

3.2 `crustacean_source`
Source files, spans, locations.

Responsibilities:
- `SourceFile`
- `FileId`
- `Span`
- line/column mapping

3.3 `crustacean_intern`
String interning and symbol names.

Responsibilities:
- intern identifier strings
- represent compact symbols
- shared naming infrastructure

3.4 `crustacean_lexer`
Tokenization.

Responsibilities:
- convert source text into tokens
- preserve spans
- produce lexical errors

3.5 `crustacean_parser`
Parsing tokens into AST.

Responsibilities:
- build CST/AST
- recover from syntax errors where possible

3.6 `crustacean_ast`
Source-level syntax tree.

Responsibilities:
- declarations
- statements
- expressions
- source-oriented type nodes

3.7 `crustacean_types`
Type system primitives and canonical type representation.

Responsibilities:
- canonical type forms
- generic substitution
- type equality helpers

3.8 `crustacean_resolver`
Name resolution.

Responsibilities:
- scopes
- symbol tables
- module resolution
- identifier binding

3.9 `crustacean_hir`
Typed high-level IR.

Responsibilities:
- resolved declarations
- typed expressions
- typed statements
- IDs for symbols/types/functions

3.10 `crustacean_lowering`
AST -> HIR lowering and HIR normalization.

Responsibilities:
- lower source AST to typed HIR
- desugar methods, copies, matches as needed later

3.11 `crustacean_diag`
Diagnostics and error reporting.

Responsibilities:
- compiler errors/warnings
- pretty-print with spans and labels

3.12 backends
- `crustacean_backend_ts`
- `crustacean_backend_go`
- `crustacean_backend_csharp`

Responsibilities:
- convert normalized HIR/MIR into target code

3.13 `crustacean_utils`
Small shared helpers that don’t fit elsewhere.

4. Root `Cargo.toml`

```toml
[workspace]
members = [
    "crates/crustc",
    "crates/crustacean_ast",
    "crates/crustacean_backend_csharp",
    "crates/crustacean_backend_go",
    "crates/crustacean_backend_ts",
    "crates/crustacean_diag",
    "crates/crustacean_hir",
    "crates/crustacean_intern",
    "crates/crustacean_lexer",
    "crates/crustacean_lowering",
    "crates/crustacean_parser",
    "crates/crustacean_resolver",
    "crates/crustacean_source",
    "crates/crustacean_types",
    "crates/crustacean_utils",
]
resolver = "2"

[workspace.package]
edition = "2024"
license = "MIT"
version = "0.1.0"

[workspace.dependencies]
thiserror = "1"
smol_str = "0.3"
clap = { version = "4", features = ["derive"] }
serde = { version = "1", features = ["derive"] }
```

5. Core architectural rule

Use IDs, not references, across compiler phases.

That means:

- AST can own trees directly
- HIR should mostly use IDs and arena-style storage

This avoids ownership headaches and makes passes simpler.

6. Foundational crate: `crustacean_source`

This crate defines spans and source files.

```rust
// crates/crustacean_source/src/lib.rs
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BytePos(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    pub file_id: FileId,
    pub start: BytePos,
    pub end: BytePos,
}

impl Span {
    pub fn new(file_id: FileId, start: u32, end: u32) -> Self {
        Self {
            file_id,
            start: BytePos(start),
            end: BytePos(end),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub id: FileId,
    pub path: Arc<str>,
    pub text: Arc<str>,
}
```

You can later add:
- line starts
- `span_to_line_col`
- snippets for diagnostics

7. String interning: `crustacean_intern`

Use interned symbols for identifiers.

```rust
// crates/crustacean_intern/src/lib.rs
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Symbol(pub u32);

#[derive(Debug, Default)]
pub struct Interner {
    map: HashMap<String, Symbol>,
    values: Vec<String>,
}

impl Interner {
    pub fn intern(&mut self, text: &str) -> Symbol {
        if let Some(sym) = self.map.get(text) {
            return *sym;
        }

        let sym = Symbol(self.values.len() as u32);
        self.values.push(text.to_owned());
        self.map.insert(text.to_owned(), sym);
        sym
    }

    pub fn resolve(&self, symbol: Symbol) -> &str {
        &self.values[symbol.0 as usize]
    }
}
```

8. Shared syntax wrapper type: `Spanned<T>`

Useful in AST.

```rust
// maybe in crustacean_utils or crustacean_source
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spanned<T> {
    pub value: T,
    pub span: Span,
}

impl<T> Spanned<T> {
    pub fn new(value: T, span: Span) -> Self {
        Self { value, span }
    }
}
```

9. Lexer crate structure

```text
crates/crustacean_lexer/src/
├── lib.rs
├── token.rs
└── lexer.rs
```

9.1 Tokens

```rust
// crates/crustacean_lexer/src/token.rs
use crustacean_intern::Symbol;
use crustacean_source::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    Identifier(Symbol),
    IntegerLiteral(i64),
    DecimalLiteral(f64),
    StringLiteral(String),

    Module,
    Use,
    Export,
    Define,
    As,
    Type,
    Record,
    Enum,
    One,
    Of,
    With,
    Function,
    Method,
    For,
    Given,
    And,
    Return,
    Begin,
    End,
    Let,
    Mutable,
    Set,
    If,
    Then,
    Else,
    While,
    Do,
    Each,
    In,
    Match,
    Case,
    True,
    False,
    List,
    Map,
    To,
    Optional,
    Result,
    Or,
    Nothing,
    Some,
    None,
    Ok,
    Error,
    Copy,
    Note,

    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Dot,
    Comma,
    Colon,
    Equal,
    DoubleEqual,
    BangEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Plus,
    Minus,
    Star,
    Slash,

    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}
```

10. AST crate design

AST should mirror source syntax closely, not semantic resolution.

Recommended file layout:

```text
crates/crustacean_ast/src/
├── lib.rs
├── decl.rs
├── expr.rs
├── stmt.rs
└── ty.rs
```

11. AST root types

```rust
// crates/crustacean_ast/src/lib.rs
pub mod decl;
pub mod expr;
pub mod stmt;
pub mod ty;

use crustacean_source::Span;
use decl::{FunctionDecl, TypeDecl, UseDecl};

#[derive(Debug, Clone)]
pub struct ModuleDecl {
    pub name: QualifiedName,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct QualifiedName {
    pub segments: Vec<Ident>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ident {
    pub symbol: crustacean_intern::Symbol,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Program {
    pub module: Option<ModuleDecl>,
    pub uses: Vec<UseDecl>,
    pub type_decls: Vec<TypeDecl>,
    pub function_decls: Vec<FunctionDecl>,
    pub method_decls: Vec<decl::MethodDecl>,
}
```

12. AST type nodes

```rust
// crates/crustacean_ast/src/ty.rs
use crate::Ident;
use crustacean_source::Span;

#[derive(Debug, Clone)]
pub struct TypeParam {
    pub name: Ident,
}

#[derive(Debug, Clone)]
pub enum TypeExprKind {
    Integer,
    Decimal,
    Boolean,
    Text,
    Nothing,
    Named {
        name: Ident,
        args: Vec<TypeExpr>,
    },
    List(Box<TypeExpr>),
    Map(Box<TypeExpr>, Box<TypeExpr>),
    Optional(Box<TypeExpr>),
    Result(Box<TypeExpr>, Box<TypeExpr>),
    Grouped(Box<TypeExpr>),
}

#[derive(Debug, Clone)]
pub struct TypeExpr {
    pub kind: TypeExprKind,
    pub span: Span,
}
```

13. AST declarations

```rust
// crates/crustacean_ast/src/decl.rs
use crate::expr::Expr;
use crate::stmt::Block;
use crate::ty::{TypeExpr, TypeParam};
use crate::{Ident, QualifiedName};
use crustacean_source::Span;

#[derive(Debug, Clone)]
pub struct UseDecl {
    pub path: QualifiedName,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FieldDecl {
    pub name: Ident,
    pub ty: TypeExpr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct RecordDecl {
    pub exported: bool,
    pub name: Ident,
    pub type_params: Vec<TypeParam>,
    pub fields: Vec<FieldDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct EnumVariantDecl {
    pub name: Ident,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub exported: bool,
    pub name: Ident,
    pub variants: Vec<EnumVariantDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct UnionVariantDecl {
    pub name: Ident,
    pub fields: Vec<FieldDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct UnionDecl {
    pub exported: bool,
    pub name: Ident,
    pub type_params: Vec<TypeParam>,
    pub variants: Vec<UnionVariantDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AliasDecl {
    pub exported: bool,
    pub name: Ident,
    pub type_params: Vec<TypeParam>,
    pub target: TypeExpr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum TypeDecl {
    Record(RecordDecl),
    Enum(EnumDecl),
    Union(UnionDecl),
    Alias(AliasDecl),
}

#[derive(Debug, Clone)]
pub struct ParamDecl {
    pub name: Ident,
    pub ty: TypeExpr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FunctionDecl {
    pub exported: bool,
    pub name: Ident,
    pub type_params: Vec<TypeParam>,
    pub params: Vec<ParamDecl>,
    pub return_ty: TypeExpr,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct MethodDecl {
    pub exported: bool,
    pub name: Ident,
    pub type_params: Vec<TypeParam>,
    pub receiver_ty: TypeExpr,
    pub params: Vec<ParamDecl>,
    pub return_ty: TypeExpr,
    pub body: Block,
    pub span: Span,
}
```

14. AST statements

```rust
// crates/crustacean_ast/src/stmt.rs
use crate::expr::{Expr, MatchPattern};
use crate::ty::TypeExpr;
use crate::Ident;
use crustacean_source::Span;

#[derive(Debug, Clone)]
pub struct Block {
    pub statements: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct LetStmt {
    pub name: Ident,
    pub mutable: bool,
    pub ty: Option<TypeExpr>,
    pub initializer: Expr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct SetStmt {
    pub name: Ident,
    pub value: Expr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct IfStmt {
    pub condition: Expr,
    pub then_block: Block,
    pub else_block: Option<Block>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct WhileStmt {
    pub condition: Expr,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ForEachStmt {
    pub item_name: Ident,
    pub iterable: Expr,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct MatchCase {
    pub pattern: MatchPattern,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct MatchStmt {
    pub subject: Expr,
    pub cases: Vec<MatchCase>,
    pub else_block: Option<Block>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ReturnStmt {
    pub value: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Let(LetStmt),
    Set(SetStmt),
    If(IfStmt),
    While(WhileStmt),
    ForEach(ForEachStmt),
    Match(MatchStmt),
    Return(ReturnStmt),
    Expr(Expr),
}
```

15. AST expressions

```rust
// crates/crustacean_ast/src/expr.rs
use crate::{Ident, QualifiedName};
use crustacean_source::Span;

#[derive(Debug, Clone)]
pub enum Literal {
    Integer(i64),
    Decimal(f64),
    Boolean(bool),
    Text(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Negate,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Equal,
    NotEqual,
    LessThan,
    LessThanOrEqual,
    GreaterThan,
    GreaterThanOrEqual,
    And,
    Or,
}

#[derive(Debug, Clone)]
pub struct FieldInit {
    pub name: Ident,
    pub value: Expr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct MapEntry {
    pub key: Expr,
    pub value: Expr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum MatchPattern {
    Name(Ident),
    BoundVariant { variant: Ident, binding: Ident },
    Some { binding: Ident, span: Span },
    None { span: Span },
    Ok { binding: Ident, span: Span },
    Error { binding: Ident, span: Span },
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    Literal(Literal),
    Name(Ident),
    Grouped(Box<Expr>),

    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },

    Call {
        callee: Box<Expr>,
        arguments: Vec<Expr>,
    },
    Member {
        base: Box<Expr>,
        member: Ident,
    },
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },

    ListLiteral(Vec<Expr>),
    MapLiteral(Vec<MapEntry>),

    RecordLiteral {
        name: Ident,
        fields: Vec<FieldInit>,
    },
    UnionLiteral {
        variant: Ident,
        fields: Vec<FieldInit>,
    },
    Copy {
        source: Box<Expr>,
        fields: Vec<FieldInit>,
    },

    Some(Box<Expr>),
    None,
    Ok(Box<Expr>),
    Error(Box<Expr>),
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}
```

16. Parser output philosophy

The parser should not decide:
- what a name refers to
- whether a union literal is valid
- the type of expressions

That all happens later.

17. Type system crate: `crustacean_types`

This crate holds canonical semantic types.

This is separate from AST `TypeExpr`.

```rust
// crates/crustacean_types/src/lib.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TypeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TypeParamId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PrimitiveType {
    Integer,
    Decimal,
    Boolean,
    Text,
    Nothing,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    Primitive(PrimitiveType),
    Named {
        id: TypeId,
        args: Vec<Type>,
    },
    TypeParam(TypeParamId),
    List(Box<Type>),
    Map(Box<Type>, Box<Type>),
    Optional(Box<Type>),
    Result(Box<Type>, Box<Type>),
    Function {
        params: Vec<Type>,
        ret: Box<Type>,
    },
}
```

Add helpers:

```rust
impl Type {
    pub fn integer() -> Self {
        Self::Primitive(PrimitiveType::Integer)
    }

    pub fn boolean() -> Self {
        Self::Primitive(PrimitiveType::Boolean)
    }

    pub fn text() -> Self {
        Self::Primitive(PrimitiveType::Text)
    }

    pub fn nothing() -> Self {
        Self::Primitive(PrimitiveType::Nothing)
    }
}
```

18. HIR crate design

HIR is resolved and typed.

Recommended file layout:

```text
crates/crustacean_hir/src/
├── lib.rs
├── decl.rs
├── expr.rs
├── ids.rs
├── stmt.rs
└── typed.rs
```

19. HIR IDs

```rust
// crates/crustacean_hir/src/ids.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ModuleId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FunctionId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MethodId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LocalId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FieldId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VariantId(pub u32);
```

20. HIR declarations

```rust
// crates/crustacean_hir/src/decl.rs
use crustacean_intern::Symbol;
use crustacean_source::Span;
use crustacean_types::{Type, TypeId, TypeParamId};

use crate::ids::{FieldId, FunctionId, LocalId, MethodId, ModuleId, VariantId};
use crate::stmt::Block;

#[derive(Debug, Clone)]
pub struct TypeParamDecl {
    pub id: TypeParamId,
    pub name: Symbol,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FieldDecl {
    pub id: FieldId,
    pub name: Symbol,
    pub ty: Type,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct RecordDecl {
    pub id: TypeId,
    pub name: Symbol,
    pub exported: bool,
    pub type_params: Vec<TypeParamDecl>,
    pub fields: Vec<FieldDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct EnumValueDecl {
    pub id: VariantId,
    pub name: Symbol,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub id: TypeId,
    pub name: Symbol,
    pub exported: bool,
    pub values: Vec<EnumValueDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct UnionVariantDecl {
    pub id: VariantId,
    pub name: Symbol,
    pub fields: Vec<FieldDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct UnionDecl {
    pub id: TypeId,
    pub name: Symbol,
    pub exported: bool,
    pub type_params: Vec<TypeParamDecl>,
    pub variants: Vec<UnionVariantDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AliasDecl {
    pub id: TypeId,
    pub name: Symbol,
    pub exported: bool,
    pub type_params: Vec<TypeParamDecl>,
    pub target: Type,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum TypeDecl {
    Record(RecordDecl),
    Enum(EnumDecl),
    Union(UnionDecl),
    Alias(AliasDecl),
}

#[derive(Debug, Clone)]
pub struct Param {
    pub id: LocalId,
    pub name: Symbol,
    pub ty: Type,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FunctionDecl {
    pub id: FunctionId,
    pub name: Symbol,
    pub exported: bool,
    pub type_params: Vec<TypeParamDecl>,
    pub params: Vec<Param>,
    pub return_ty: Type,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct MethodDecl {
    pub id: MethodId,
    pub name: Symbol,
    pub exported: bool,
    pub type_params: Vec<TypeParamDecl>,
    pub receiver_ty: Type,
    pub self_param: Param,
    pub params: Vec<Param>,
    pub return_ty: Type,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Module {
    pub id: ModuleId,
    pub name: Vec<Symbol>,
    pub types: Vec<TypeDecl>,
    pub functions: Vec<FunctionDecl>,
    pub methods: Vec<MethodDecl>,
}
```

21. HIR expressions

Every expression has a resolved type.

```rust
// crates/crustacean_hir/src/expr.rs
use crustacean_source::Span;
use crustacean_types::{Type, TypeId};

use crate::ids::{FieldId, FunctionId, LocalId, MethodId, VariantId};

#[derive(Debug, Clone)]
pub enum Literal {
    Integer(i64),
    Decimal(f64),
    Boolean(bool),
    Text(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Negate,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Equal,
    NotEqual,
    LessThan,
    LessThanOrEqual,
    GreaterThan,
    GreaterThanOrEqual,
    And,
    Or,
}

#[derive(Debug, Clone)]
pub struct FieldInit {
    pub field_id: FieldId,
    pub value: Expr,
}

#[derive(Debug, Clone)]
pub struct MapEntry {
    pub key: Expr,
    pub value: Expr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntrinsicOp {
    Length,
    Append,
    GetList,
    GetMap,
    ContainsText,
    ToText,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    Literal(Literal),

    LocalRef(LocalId),

    Call {
        function_id: FunctionId,
        type_args: Vec<Type>,
        arguments: Vec<Expr>,
    },

    MethodCall {
        method_id: MethodId,
        type_args: Vec<Type>,
        receiver: Box<Expr>,
        arguments: Vec<Expr>,
    },

    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },

    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },

    FieldAccess {
        base: Box<Expr>,
        field_id: FieldId,
    },

    ListLiteral {
        item_type: Type,
        items: Vec<Expr>,
    },

    MapLiteral {
        key_type: Type,
        value_type: Type,
        entries: Vec<MapEntry>,
    },

    RecordConstruct {
        type_id: TypeId,
        type_args: Vec<Type>,
        fields: Vec<FieldInit>,
    },

    RecordCopy {
        source: Box<Expr>,
        fields: Vec<FieldInit>,
    },

    EnumValue {
        type_id: TypeId,
        variant_id: VariantId,
    },

    UnionConstruct {
        type_id: TypeId,
        type_args: Vec<Type>,
        variant_id: VariantId,
        fields: Vec<FieldInit>,
    },

    Some(Box<Expr>),
    None {
        inner_type: Type,
    },

    Ok {
        value: Box<Expr>,
        error_type: Type,
    },

    Error {
        value: Box<Expr>,
        ok_type: Type,
    },

    Intrinsic {
        op: IntrinsicOp,
        type_args: Vec<Type>,
        arguments: Vec<Expr>,
    },
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub ty: Type,
    pub span: Span,
}
```

22. HIR statements

```rust
// crates/crustacean_hir/src/stmt.rs
use crustacean_intern::Symbol;
use crustacean_source::Span;
use crustacean_types::Type;

use crate::expr::Expr;
use crate::ids::{LocalId, VariantId};

#[derive(Debug, Clone)]
pub struct LocalDecl {
    pub id: LocalId,
    pub name: Symbol,
    pub ty: Type,
    pub mutable: bool,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Block {
    pub statements: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct IfStmt {
    pub condition: Expr,
    pub then_block: Block,
    pub else_block: Option<Block>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct WhileStmt {
    pub condition: Expr,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ForEachStmt {
    pub item_local: LocalDecl,
    pub iterable: Expr,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum Pattern {
    EnumValue {
        variant_id: VariantId,
    },
    UnionVariant {
        variant_id: VariantId,
        binding: Option<LocalDecl>,
    },
    Some {
        binding: LocalDecl,
    },
    None,
    Ok {
        binding: LocalDecl,
    },
    Error {
        binding: LocalDecl,
    },
}

#[derive(Debug, Clone)]
pub struct MatchCase {
    pub pattern: Pattern,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum Stmt {
    LocalDecl {
        local: LocalDecl,
        initializer: Expr,
    },
    Assign {
        local_id: LocalId,
        value: Expr,
        span: Span,
    },
    If(IfStmt),
    While(WhileStmt),
    ForEach(ForEachStmt),
    Match {
        subject: Expr,
        cases: Vec<MatchCase>,
        else_block: Option<Block>,
        span: Span,
    },
    Return {
        value: Option<Expr>,
        span: Span,
    },
    Expr {
        expr: Expr,
        span: Span,
    },
}
```

23. Why HIR stores `ty` on every expression

Because it makes later passes much simpler:

- backend emission
- match lowering
- generic substitution
- diagnostics

You don’t want later passes re-deriving types.

24. Resolver crate structure

```text
crates/crustacean_resolver/src/
├── lib.rs
├── scope.rs
└── symbols.rs
```

Main job:
- map AST names to declarations
- build symbol environments
- detect duplicates and missing names

A practical model:

```rust
pub enum ResolvedSymbol {
    Type(crustacean_types::TypeId),
    Function(crustacean_hir::ids::FunctionId),
    Method(crustacean_hir::ids::MethodId),
    Local(crustacean_hir::ids::LocalId),
    Field(crustacean_hir::ids::FieldId),
    Variant(crustacean_hir::ids::VariantId),
    TypeParam(crustacean_types::TypeParamId),
}
```

25. Diagnostics crate

Core diagnostic type:

```rust
// crates/crustacean_diag/src/lib.rs
use crustacean_source::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Note,
}

#[derive(Debug, Clone)]
pub struct Label {
    pub span: Span,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub severity: Severity,
    pub message: String,
    pub labels: Vec<Label>,
}
```

26. Lowering crate responsibilities

`crustacean_lowering` should do:

- convert AST declarations to HIR declarations
- resolve names
- resolve source `TypeExpr` to semantic `Type`
- infer local types where allowed
- attach resolved expression types
- validate match exhaustiveness
- produce diagnostics

A useful API:

```rust
pub fn lower_program(
    ast: &crustacean_ast::Program,
    ctx: &mut LoweringContext,
) -> Result<crustacean_hir::decl::Module, Vec<crustacean_diag::Diagnostic>>;
```

27. Backend trait

Define a common backend interface.

```rust
pub trait Backend {
    fn emit_module(
        &self,
        module: &crustacean_hir::decl::Module,
        ctx: &BackendContext,
    ) -> Result<String, BackendError>;
}

pub struct BackendContext<'a> {
    pub interner: &'a crustacean_intern::Interner,
}
```

28. Recommended first implementation subset

In Rust, don’t build every crate fully at once.

Phase 1:
- source
- intern
- lexer
- ast
- parser
- diag
- `crustc` that prints AST

Phase 2:
- types
- hir
- lowering for records/functions/basic expressions

Phase 3:
- TypeScript backend

Phase 4:
- unions, match, generics

Phase 5:
- Go/C# backends

29. Suggested parser shape

For Rust, I’d use either:

- hand-written recursive descent
- `chumsky` if you want parser-combinator ergonomics

For Crustacean’s explicit syntax, handwritten recursive descent is a strong choice.

Why:
- grammar is controlled
- diagnostics can be tailored
- easier incremental refinement

30. Important Rust design choices

30.1 Prefer `Box` for recursive AST nodes
That keeps enum sizes sane.

30.2 Prefer IDs in HIR
Avoid storing references to declarations directly.

30.3 Keep AST and HIR separate
Do not blur parsing and type checking.

30.4 Use `Symbol` rather than `String` for identifiers
Better memory use and easier equality checks.

30.5 Preserve `Span` everywhere important
Diagnostics quality matters a lot for LLM-assisted repair.

31. Example HIR for a small function

Source:

```text
function add
    visibility private
    parameter left as integer
    parameter right as integer
    returns integer
begin
    return left + right
end
```

HIR conceptually becomes:

- function `add`
- params `left`, `right`
- return type `integer`
- body:
  - return binary add(local left, local right)

This maps very naturally to the structs above.

32. Crate dependency direction

Keep dependencies mostly one-way.

Recommended rough graph:

```text
source      intern
   \         /
    \       /
      lexer
        |
       ast
        |
      parser
        |
      types
        |
     resolver
        |
       hir
        |
     lowering
        |
   backends / cli
```

More practically:

- `ast` depends on `source`, `intern`
- `lexer` depends on `source`, `intern`
- `parser` depends on `lexer`, `ast`, `diag`
- `types` independent
- `hir` depends on `source`, `intern`, `types`
- `resolver` depends on `ast`, `hir`, `types`, `diag`
- `lowering` depends on `ast`, `hir`, `resolver`, `types`, `diag`
- backends depend on `hir`, `intern`

33. Small refinement: intern module names too

For qualified names, using `Vec<Symbol>` is better than strings.
You already saw that in the HIR `Module`.

34. Suggested `crustc` CLI shape

Commands:

```text
crustc check examples/hello.crs
crustc emit-ts examples/hello.crs
crustc emit-go examples/hello.crs
crustc emit-csharp examples/hello.crs
```

Rust `clap` example:

```rust
use clap::{Parser, Subcommand};

#[derive(Parser)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    Check { path: String },
    EmitTs { path: String },
    EmitGo { path: String },
    EmitCsharp { path: String },
}
```

35. Strong recommendation on testing

Use three test styles:

1. lexer tests
- source -> token stream

2. parser snapshot tests
- source -> AST debug dump

3. lowering/backend snapshot tests
- source -> HIR dump -> generated code

This is especially good for a language project.

36. Minimal viable data model summary

If you want the shortest set of essential core types, they are:

- `Span`
- `Symbol`
- AST:
  - `Program`
  - `TypeExpr`
  - `TypeDecl`
  - `FunctionDecl`
  - `MethodDecl`
  - `Stmt`
  - `Expr`
- semantic `Type`
- HIR:
  - `Module`
  - `TypeDecl`
  - `FunctionDecl`
  - `MethodDecl`
  - `Stmt`
  - `Expr`
  - IDs for all declarations

That is the backbone.

37. My recommendation

If you start today, implement exactly this first:

- `crustacean_source`
- `crustacean_intern`
- `crustacean_lexer`
- `crustacean_ast`
- `crustacean_parser`
- `crustacean_diag`

Then parse and print this successfully:

```text
module examples.math

function add
    visibility public
    parameter left as integer
    parameter right as integer
    returns integer
begin
    return left + right
end
```

Only after that, add:

- `crustacean_types`
- `crustacean_hir`
- `crustacean_lowering`

38. Best next step

The most useful next deliverable would be one of these:

1. a concrete Rust file tree with starter code for each crate
2. a handwritten recursive-descent parser skeleton in Rust
3. Rust definitions for HIR + lowering context
4. a full end-to-end prototype for parsing one Crustacean file

If you want, I can do the most practical one next:
write the actual starter Rust code for the workspace, including `Cargo.toml` files and the initial AST/HIR definitions.