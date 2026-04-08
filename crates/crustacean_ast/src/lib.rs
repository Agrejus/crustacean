use crustacean_source::SourceSpan;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Program {
    pub module: Option<QualifiedName>,
    pub uses: Vec<UseDecl>,
    pub declarations: Vec<Decl>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QualifiedName(pub Vec<String>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UseDecl {
    pub line: usize,
    pub span: SourceSpan,
    pub path: QualifiedName,
    pub alias: Option<String>,
    pub exposing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalBindingDecl {
    pub line: usize,
    pub span: SourceSpan,
    pub path: QualifiedName,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decl {
    Function(FunctionDecl),
    Record(RecordDecl),
    Enum(EnumDecl),
    Alias(TypeAliasDecl),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionDecl {
    pub line: usize,
    pub span: SourceSpan,
    pub name: String,
    pub exported: bool,
    pub is_pure: bool,
    pub runs_asynchronously: bool,
    pub external_binding: Option<ExternalBindingDecl>,
    pub type_params: Vec<String>,
    pub parameters: Vec<ParamDecl>,
    pub return_type: TypeExpr,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordDecl {
    pub line: usize,
    pub span: SourceSpan,
    pub name: String,
    pub exported: bool,
    pub type_params: Vec<String>,
    pub fields: Vec<FieldDecl>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumDecl {
    pub line: usize,
    pub span: SourceSpan,
    pub name: String,
    pub exported: bool,
    pub type_params: Vec<String>,
    pub variants: Vec<EnumVariantDecl>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeAliasDecl {
    pub line: usize,
    pub span: SourceSpan,
    pub name: String,
    pub exported: bool,
    pub type_params: Vec<String>,
    pub target: TypeExpr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDecl {
    pub line: usize,
    pub span: SourceSpan,
    pub name: String,
    pub ty: TypeExpr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamDecl {
    pub line: usize,
    pub span: SourceSpan,
    pub name: String,
    pub ty: TypeExpr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumVariantDecl {
    pub line: usize,
    pub span: SourceSpan,
    pub name: String,
    pub payload_type: Option<TypeExpr>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Block {
    pub statements: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    Let {
        line: usize,
        span: SourceSpan,
        name: String,
        mutable: bool,
        ty: Option<TypeExpr>,
        value: Expr,
    },
    Set {
        line: usize,
        span: SourceSpan,
        name: String,
        value: Expr,
    },
    SetCollection {
        line: usize,
        span: SourceSpan,
        collection: Expr,
        access: CollectionAccessKind,
        index: Expr,
        value: Expr,
    },
    If {
        line: usize,
        span: SourceSpan,
        condition: Expr,
        then_block: Block,
        else_block: Option<Block>,
    },
    While {
        line: usize,
        span: SourceSpan,
        condition: Expr,
        body: Block,
    },
    ForEach {
        line: usize,
        span: SourceSpan,
        item_name: String,
        iterable: Expr,
        body: Block,
    },
    Return {
        line: usize,
        span: SourceSpan,
        value: Option<Expr>,
    },
    Match {
        line: usize,
        span: SourceSpan,
        subject: Expr,
        arms: Vec<MatchArm>,
    },
    Expr {
        line: usize,
        span: SourceSpan,
        expr: Expr,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeExpr {
    pub line: usize,
    pub span: SourceSpan,
    pub kind: TypeExprKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeExprKind {
    Primitive(PrimitiveType),
    Named {
        name: QualifiedName,
        arguments: Vec<TypeExpr>,
    },
    Function {
        parameters: Vec<TypeExpr>,
        return_type: Box<TypeExpr>,
    },
    Pair(Box<TypeExpr>, Box<TypeExpr>),
    Task(Box<TypeExpr>),
    List(Box<TypeExpr>),
    Map(Box<TypeExpr>, Box<TypeExpr>),
    Optional(Box<TypeExpr>),
    Result(Box<TypeExpr>, Box<TypeExpr>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrimitiveType {
    Integer,
    Decimal,
    Boolean,
    Text,
    Nothing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expr {
    pub line: usize,
    pub span: SourceSpan,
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
        return_type: TypeExpr,
        body: Box<Expr>,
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
        access: CollectionAccessKind,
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
        type_arguments: Vec<TypeExpr>,
        fields: Vec<RecordFieldValue>,
    },
    EnumValue {
        enum_name: String,
        type_arguments: Vec<TypeExpr>,
        variant_name: String,
        payload: Option<Box<Expr>>,
    },
    Some(Box<Expr>),
    None,
    Ok(Box<Expr>),
    Error(Box<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectionAccessKind {
    Unknown,
    AtIndex,
    ForKey,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchArm {
    pub line: usize,
    pub span: SourceSpan,
    pub pattern: MatchPattern,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchPattern {
    pub line: usize,
    pub span: SourceSpan,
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
        variant_name: String,
        binding: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordFieldValue {
    pub line: usize,
    pub span: SourceSpan,
    pub name: String,
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapEntryExpr {
    pub line: usize,
    pub span: SourceSpan,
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
