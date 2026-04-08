use crustacean_types::Type;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Module {
    pub name: Option<String>,
    pub uses: Vec<UseDecl>,
    pub aliases: Vec<TypeAliasDecl>,
    pub records: Vec<RecordDecl>,
    pub enums: Vec<EnumDecl>,
    pub functions: Vec<FunctionDecl>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UseDecl {
    pub line: usize,
    pub path: String,
    pub alias: Option<String>,
    pub exposing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalBindingDecl {
    pub package_alias: String,
    pub member_path: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeAliasDecl {
    pub line: usize,
    pub name: String,
    pub exported: bool,
    pub type_params: Vec<String>,
    pub target: Type,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordDecl {
    pub line: usize,
    pub name: String,
    pub exported: bool,
    pub type_params: Vec<String>,
    pub fields: Vec<FieldDecl>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumDecl {
    pub line: usize,
    pub name: String,
    pub exported: bool,
    pub type_params: Vec<String>,
    pub variants: Vec<EnumVariantDecl>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumVariantDecl {
    pub line: usize,
    pub name: String,
    pub payload_type: Option<Type>,
}

impl fmt::Display for EnumVariantDecl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDecl {
    pub line: usize,
    pub name: String,
    pub ty: Type,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionDecl {
    pub line: usize,
    pub name: String,
    pub exported: bool,
    pub is_pure: bool,
    pub runs_asynchronously: bool,
    pub external_binding: Option<ExternalBindingDecl>,
    pub type_params: Vec<String>,
    pub parameters: Vec<ParamDecl>,
    pub return_type: Type,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamDecl {
    pub line: usize,
    pub name: String,
    pub ty: Type,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Block {
    pub statements: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    Let {
        line: usize,
        name: String,
        mutable: bool,
        ty: Type,
        value: Expr,
    },
    Set {
        line: usize,
        name: String,
        value: Expr,
    },
    SetCollection {
        line: usize,
        collection: Expr,
        access: CollectionAccessKind,
        index: Expr,
        value: Expr,
    },
    If {
        line: usize,
        condition: Expr,
        then_block: Block,
        else_block: Option<Block>,
    },
    While {
        line: usize,
        condition: Expr,
        body: Block,
    },
    ForEach {
        line: usize,
        item_name: String,
        item_type: Type,
        iterable: Expr,
        body: Block,
    },
    Return {
        line: usize,
        value: Option<Expr>,
    },
    Match {
        line: usize,
        subject: Expr,
        arms: Vec<MatchArm>,
    },
    Expr {
        line: usize,
        expr: Expr,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expr {
    pub line: usize,
    pub ty: Type,
    pub kind: ExprKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExprKind {
    Integer(i64),
    Decimal(String),
    Boolean(bool),
    Text(String),
    Name(String),
    List(Vec<Expr>),
    Map(Vec<MapEntryExpr>),
    Pair {
        first: Box<Expr>,
        second: Box<Expr>,
    },
    Lambda {
        parameters: Vec<ParamDecl>,
        return_type: Type,
        body: Box<Expr>,
    },
    EnumValue {
        enum_name: String,
        type_arguments: Vec<Type>,
        variant_name: String,
        is_tagged: bool,
        payload: Option<Box<Expr>>,
    },
    BuiltinCall {
        kind: BuiltinCallKind,
        arguments: Vec<Expr>,
    },
    Call {
        callee: Box<Expr>,
        arguments: Vec<Expr>,
        asynchronously: bool,
    },
    Wait {
        expr: Box<Expr>,
    },
    Member {
        base: Box<Expr>,
        member: String,
    },
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    RecordLiteral {
        type_name: String,
        type_arguments: Vec<Type>,
        fields: Vec<RecordFieldValue>,
    },
    Some(Box<Expr>),
    None,
    Ok(Box<Expr>),
    Error(Box<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectionAccessKind {
    AtIndex,
    ForKey,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchArm {
    pub line: usize,
    pub pattern: MatchPattern,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchPattern {
    pub line: usize,
    pub kind: MatchPatternKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatchPatternKind {
    Wildcard,
    Integer(i64),
    Decimal(String),
    Boolean(bool),
    Text(String),
    Some(Option<String>),
    None,
    Ok(Option<String>),
    Error(Option<String>),
    Variant {
        enum_name: String,
        variant_name: String,
        binding: Option<String>,
        payload_type: Option<Type>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuiltinCallKind {
    Length,
    Contains,
    Append,
    ToText,
    ToJson,
    StartsWith,
    EndsWith,
    Trim,
    Join,
    Uppercase,
    Lowercase,
    Split,
    ReplaceAll,
    CurrentUnixSeconds,
    CurrentUnixMilliseconds,
    Absolute,
    Minimum,
    Maximum,
    Transform,
    Filter,
    SendHttp,
    ReadTextFile,
    Get,
    IsSome,
    IsNone,
    ValueOr,
    IsOk,
    IsError,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordFieldValue {
    pub line: usize,
    pub name: String,
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapEntryExpr {
    pub line: usize,
    pub key: Expr,
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnaryOp {
    Negate,
    Not,
}

#[derive(Debug, Clone, PartialEq, Eq)]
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
