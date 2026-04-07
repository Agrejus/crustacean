use crustacean_ast::{
    BinaryOp, Block, Decl, EnumDecl, EnumVariantDecl, Expr, ExprKind, FieldDecl, FunctionDecl,
    MapEntryExpr, MatchArm, MatchPattern, MatchPatternKind, ParamDecl, PrimitiveType, Program,
    QualifiedName, RecordDecl, RecordFieldValue, Stmt, TypeAliasDecl, TypeExpr, TypeExprKind,
    UnaryOp, UseDecl,
};
use crustacean_diag::Diagnostic;
use crustacean_lexer::{lex, Token, TokenKind};
use crustacean_source::{SourceFile, SourceSpan};

#[derive(Debug, Clone)]
pub struct ParseResult {
    pub program: Program,
    pub diagnostics: Vec<Diagnostic>,
    pub token_count: usize,
}

pub fn parse_source(source: &SourceFile) -> ParseResult {
    let tokens = lex(source);
    let token_count = tokens.len();
    let mut parser = Parser::new(tokens);
    let program = parser.parse_program();

    ParseResult {
        program,
        diagnostics: parser.diagnostics,
        token_count,
    }
}

struct Parser {
    tokens: Vec<Token>,
    index: usize,
    diagnostics: Vec<Diagnostic>,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            index: 0,
            diagnostics: Vec::new(),
        }
    }

    fn parse_program(&mut self) -> Program {
        let mut program = Program::default();
        self.skip_separators();

        while !self.is_eof() {
            self.skip_separators();
            if self.is_eof() {
                break;
            }

            if self.match_word("module") {
                if program.module.is_some() {
                    self.push_current("only one module declaration is allowed per file");
                } else if let Some(name) = self.parse_qualified_name() {
                    program.module = Some(name);
                }
                self.skip_separators();
                continue;
            }

            if self.match_word("use") {
                let use_span = self.previous_span();
                if let Some((path, path_span)) = self.parse_qualified_name_with_span() {
                    let alias = if self.match_word("as") {
                        self.expect_identifier()
                    } else {
                        None
                    };
                    let exposing = if self.match_word("exposing") {
                        self.parse_identifier_list().unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    let end_span = if alias.is_some() {
                        self.previous_span()
                    } else if !exposing.is_empty() {
                        self.previous_span()
                    } else {
                        path_span
                    };
                    program.uses.push(UseDecl {
                        line: use_span.start.line,
                        span: span_from_to(use_span, end_span),
                        path,
                        alias,
                        exposing,
                    });
                }
                self.skip_separators();
                continue;
            }

            if let Some(decl) = self.parse_declaration() {
                program.declarations.push(decl);
            } else {
                self.push_current("unrecognized top-level syntax");
                self.bump();
            }

            self.skip_separators();
        }

        program
    }

    fn parse_declaration(&mut self) -> Option<Decl> {
        let exported = self.match_word("export");
        if !self.match_word("define") {
            if exported {
                self.push_current("expected `define` after `export`");
            }
            return None;
        }

        if self.match_word("function") {
            return self.parse_function(exported).map(Decl::Function);
        }

        let (name, name_span) = self.expect_identifier_with_span()?;
        let type_params = self.parse_decl_type_params()?;
        self.expect_word("as");

        if self.match_word("record") {
            return self
                .parse_record(exported, name, name_span, type_params)
                .map(Decl::Record);
        }

        if self.match_word("enum") {
            return self
                .parse_enum(exported, name, name_span, type_params)
                .map(Decl::Enum);
        }

        if self.match_word("alias") {
            return self
                .parse_alias(exported, name, name_span, type_params)
                .map(Decl::Alias);
        }

        self.push_current("expected `record`, `enum`, or `alias` after `as`");
        None
    }

    fn parse_alias(
        &mut self,
        exported: bool,
        name: String,
        name_span: SourceSpan,
        type_params: Vec<String>,
    ) -> Option<TypeAliasDecl> {
        self.expect_word("of");
        let target = self.parse_type()?;
        Some(TypeAliasDecl {
            line: name_span.start.line,
            span: span_from_to(name_span, target.span),
            name,
            exported,
            type_params,
            target,
        })
    }

    fn parse_record(
        &mut self,
        exported: bool,
        name: String,
        name_span: SourceSpan,
        type_params: Vec<String>,
    ) -> Option<RecordDecl> {
        let line = name_span.start.line;
        self.expect_word("with");
        self.skip_required_separator("record fields should start on a new line");
        let mut fields = Vec::new();

        while !self.is_eof() && !self.check_word("end") {
            self.skip_separators();
            if self.check_word("end") {
                break;
            }

            let (field_name, field_span) = self.expect_identifier_with_span()?;
            let field_line = field_span.start.line;
            self.expect_word("as");
            let ty = self.parse_type()?;
            fields.push(FieldDecl {
                line: field_line,
                span: span_from_to(field_span, ty.span),
                name: field_name,
                ty,
            });
            self.skip_required_separator("record fields must be separated");
        }

        self.expect_word("end");
        Some(RecordDecl {
            line,
            span: span_from_to(name_span, self.previous_span()),
            name,
            exported,
            type_params,
            fields,
        })
    }

    fn parse_enum(
        &mut self,
        exported: bool,
        name: String,
        name_span: SourceSpan,
        type_params: Vec<String>,
    ) -> Option<EnumDecl> {
        let line = name_span.start.line;
        self.expect_word("with");
        self.skip_required_separator("enum variants should start on a new line");
        let mut variants = Vec::new();

        while !self.is_eof() && !self.check_word("end") {
            self.skip_separators();
            if self.check_word("end") {
                break;
            }

            let (variant_name, variant_span) = self.expect_identifier_with_span()?;
            let variant_line = variant_span.start.line;
            let payload_type = if self.check_word("end")
                || self.check_newline()
                || self.check_word("note")
            {
                None
            } else {
                Some(self.parse_type()?)
            };
            let end_span = payload_type.as_ref().map(|ty| ty.span).unwrap_or(variant_span);
            variants.push(EnumVariantDecl {
                line: variant_line,
                span: span_from_to(variant_span, end_span),
                name: variant_name,
                payload_type,
            });
            self.skip_required_separator("enum variants must be separated");
        }

        self.expect_word("end");
        Some(EnumDecl {
            line,
            span: span_from_to(name_span, self.previous_span()),
            name,
            exported,
            type_params,
            variants,
        })
    }

    fn parse_function(&mut self, exported: bool) -> Option<FunctionDecl> {
        let (name, name_span) = self.expect_identifier_with_span()?;
        let type_params = self.parse_decl_type_params()?;
        let line = name_span.start.line;
        self.skip_separators();
        self.expect_word("given");
        let parameters = self.parse_parameters()?;
        self.skip_separators();
        self.expect_word("return");
        let return_type = self.parse_type()?;
        self.skip_separators();
        self.expect_word("begin");
        let body = self.parse_block_until(&["end"])?;
        self.expect_word("end");

        Some(FunctionDecl {
            line,
            span: span_from_to(name_span, self.previous_span()),
            name,
            exported,
            type_params,
            parameters,
            return_type,
            body,
        })
    }

    fn parse_parameters(&mut self) -> Option<Vec<ParamDecl>> {
        let mut parameters = Vec::new();

        loop {
            self.skip_separators();
            let (name, name_span) = self.expect_identifier_with_span()?;
            let line = name_span.start.line;
            self.expect_word("as");
            let ty = self.parse_type()?;
            parameters.push(ParamDecl {
                line,
                span: span_from_to(name_span, ty.span),
                name,
                ty,
            });
            self.skip_separators();

            if !self.match_word("and") {
                break;
            }
        }

        Some(parameters)
    }

    fn parse_decl_type_params(&mut self) -> Option<Vec<String>> {
        if !self.match_word("of") {
            return Some(Vec::new());
        }

        self.parse_identifier_list()
    }

    fn parse_identifier_list(&mut self) -> Option<Vec<String>> {
        let mut items = Vec::new();
        items.push(self.expect_identifier()?);
        while self.match_word("and") || self.match_symbol(',') {
            items.push(self.expect_identifier()?);
        }
        Some(items)
    }

    fn parse_type_arguments(&mut self) -> Option<Vec<TypeExpr>> {
        if !self.match_word("of") {
            return Some(Vec::new());
        }

        let mut arguments = Vec::new();
        arguments.push(self.parse_type()?);
        while self.match_word("and") {
            arguments.push(self.parse_type()?);
        }
        Some(arguments)
    }

    fn parse_match_pattern(&mut self) -> Option<MatchPattern> {
        let line = self.current_span().start.line;
        let start = self.current_span();

        if self.match_word("some") {
            let binding = if self.check_word("then") {
                None
            } else {
                Some(self.expect_identifier()?)
            };
            return Some(MatchPattern {
                line,
                span: span_from_to(start, self.previous_span()),
                kind: MatchPatternKind::Some(binding),
            });
        }

        if self.match_word("none") {
            return Some(MatchPattern {
                line,
                span: start,
                kind: MatchPatternKind::None,
            });
        }

        if self.match_word("ok") {
            let binding = if self.check_word("then") {
                None
            } else {
                Some(self.expect_identifier()?)
            };
            return Some(MatchPattern {
                line,
                span: span_from_to(start, self.previous_span()),
                kind: MatchPatternKind::Ok(binding),
            });
        }

        if self.match_word("error") {
            let binding = if self.check_word("then") {
                None
            } else {
                Some(self.expect_identifier()?)
            };
            return Some(MatchPattern {
                line,
                span: span_from_to(start, self.previous_span()),
                kind: MatchPatternKind::Error(binding),
            });
        }

        let (variant_name, variant_span) = self.expect_identifier_with_span()?;
        let binding = if self.check_word("then") {
            None
        } else {
            Some(self.expect_identifier()?)
        };
        Some(MatchPattern {
            line,
            span: span_from_to(variant_span, self.previous_span()),
            kind: MatchPatternKind::Variant {
                variant_name,
                binding,
            },
        })
    }

    fn parse_block_until(&mut self, terminators: &[&str]) -> Option<Block> {
        let mut statements = Vec::new();
        self.skip_separators();

        while !self.is_eof() && !terminators.iter().any(|word| self.check_word(word)) {
            let stmt = self.parse_statement()?;
            statements.push(stmt);
            self.skip_separators();
        }

        Some(Block { statements })
    }

    fn parse_statement(&mut self) -> Option<Stmt> {
        if self.match_word("let") {
            let let_span = self.previous_span();
            let line = let_span.start.line;
            let mutable = self.match_word("mutable");
            let name = self.expect_identifier()?;
            let ty = if self.match_word("as") {
                Some(self.parse_type()?)
            } else {
                None
            };
            self.expect_operator("=");
            let value = self.parse_expression()?;
            return Some(Stmt::Let {
                line,
                span: span_from_to(let_span, value.span),
                name,
                mutable,
                ty,
                value,
            });
        }

        if self.match_word("set") {
            let set_span = self.previous_span();
            let line = set_span.start.line;
            let name = self.expect_identifier()?;
            self.expect_operator("=");
            let value = self.parse_expression()?;
            return Some(Stmt::Set {
                line,
                span: span_from_to(set_span, value.span),
                name,
                value,
            });
        }

        if self.match_word("if") {
            let if_span = self.previous_span();
            let line = if_span.start.line;
            let condition = self.parse_expression()?;
            self.expect_word("then");
            let then_block = self.parse_block_until(&["else", "end"])?;
            let else_block = if self.match_word("else") {
                Some(self.parse_block_until(&["end"])?)
            } else {
                None
            };
            self.expect_word("end");
            return Some(Stmt::If {
                line,
                span: span_from_to(if_span, self.previous_span()),
                condition,
                then_block,
                else_block,
            });
        }

        if self.match_word("while") {
            let while_span = self.previous_span();
            let line = while_span.start.line;
            let condition = self.parse_expression()?;
            self.expect_word("do");
            let body = self.parse_block_until(&["end"])?;
            self.expect_word("end");
            return Some(Stmt::While {
                line,
                span: span_from_to(while_span, self.previous_span()),
                condition,
                body,
            });
        }

        if self.match_word("for") {
            let for_span = self.previous_span();
            let line = for_span.start.line;
            self.expect_word("each");
            let item_name = self.expect_identifier()?;
            self.expect_word("in");
            let iterable = self.parse_expression()?;
            self.expect_word("do");
            let body = self.parse_block_until(&["end"])?;
            self.expect_word("end");
            return Some(Stmt::ForEach {
                line,
                span: span_from_to(for_span, self.previous_span()),
                item_name,
                iterable,
                body,
            });
        }

        if self.match_word("return") {
            let return_span = self.previous_span();
            let line = return_span.start.line;
            if self.check_newline() || self.check_word("end") || self.check_word("else") {
                return Some(Stmt::Return {
                    line,
                    span: return_span,
                    value: None,
                });
            }
            let value = self.parse_expression()?;
            return Some(Stmt::Return {
                line,
                span: span_from_to(return_span, value.span),
                value: Some(value),
            });
        }

        if self.match_word("match") {
            let match_span = self.previous_span();
            let line = match_span.start.line;
            let subject = self.parse_expression()?;
            self.skip_required_separator("match arms must start on a new line");
            let mut arms = Vec::new();

            while !self.is_eof() && !self.check_word("end") {
                self.skip_separators();
                if self.check_word("end") {
                    break;
                }
                self.expect_word("when");
                let pattern = self.parse_match_pattern()?;
                self.expect_word("then");
                let body = self.parse_block_until(&["when", "end"])?;
                arms.push(MatchArm {
                    line: pattern.line,
                    span: span_from_to(pattern.span, block_end_span(&body).unwrap_or(pattern.span)),
                    pattern,
                    body,
                });
                self.skip_separators();
            }

            self.expect_word("end");
            return Some(Stmt::Match {
                line,
                span: span_from_to(match_span, self.previous_span()),
                subject,
                arms,
            });
        }

        let expr = self.parse_expression()?;
        Some(Stmt::Expr {
            line: expr.line,
            span: expr.span,
            expr,
        })
    }

    fn parse_expression(&mut self) -> Option<Expr> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Option<Expr> {
        let mut expr = self.parse_and()?;
        while self.match_word("or") {
            let line = expr.line;
            let right = self.parse_and()?;
            expr = self.make_expr(
                line,
                span_from_to(expr.span, right.span),
                ExprKind::Binary {
                    op: BinaryOp::Or,
                    left: Box::new(expr),
                    right: Box::new(right),
                },
            );
        }
        Some(expr)
    }

    fn parse_and(&mut self) -> Option<Expr> {
        let mut expr = self.parse_equality()?;
        while self.match_word("and") {
            let line = expr.line;
            let right = self.parse_equality()?;
            expr = self.make_expr(
                line,
                span_from_to(expr.span, right.span),
                ExprKind::Binary {
                    op: BinaryOp::And,
                    left: Box::new(expr),
                    right: Box::new(right),
                },
            );
        }
        Some(expr)
    }

    fn parse_equality(&mut self) -> Option<Expr> {
        let mut expr = self.parse_comparison()?;
        loop {
            if self.match_operator("==") {
                let line = expr.line;
                let right = self.parse_comparison()?;
                expr = self.make_expr(
                    line,
                    span_from_to(expr.span, right.span),
                    ExprKind::Binary {
                        op: BinaryOp::Equal,
                        left: Box::new(expr),
                        right: Box::new(right),
                    },
                );
            } else if self.match_operator("!=") {
                let line = expr.line;
                let right = self.parse_comparison()?;
                expr = self.make_expr(
                    line,
                    span_from_to(expr.span, right.span),
                    ExprKind::Binary {
                        op: BinaryOp::NotEqual,
                        left: Box::new(expr),
                        right: Box::new(right),
                    },
                );
            } else {
                break;
            }
        }
        Some(expr)
    }

    fn parse_comparison(&mut self) -> Option<Expr> {
        let mut expr = self.parse_term()?;
        loop {
            let op = if self.match_operator("<") {
                Some(BinaryOp::LessThan)
            } else if self.match_operator("<=") {
                Some(BinaryOp::LessThanOrEqual)
            } else if self.match_operator(">") {
                Some(BinaryOp::GreaterThan)
            } else if self.match_operator(">=") {
                Some(BinaryOp::GreaterThanOrEqual)
            } else {
                None
            };

            if let Some(op) = op {
                let line = expr.line;
                let right = self.parse_term()?;
                expr = self.make_expr(
                    line,
                    span_from_to(expr.span, right.span),
                    ExprKind::Binary {
                        op,
                        left: Box::new(expr),
                        right: Box::new(right),
                    },
                );
            } else {
                break;
            }
        }
        Some(expr)
    }

    fn parse_term(&mut self) -> Option<Expr> {
        let mut expr = self.parse_factor()?;
        loop {
            let op = if self.match_operator("+") {
                Some(BinaryOp::Add)
            } else if self.match_operator("-") {
                Some(BinaryOp::Subtract)
            } else {
                None
            };

            if let Some(op) = op {
                let line = expr.line;
                let right = self.parse_factor()?;
                expr = self.make_expr(
                    line,
                    span_from_to(expr.span, right.span),
                    ExprKind::Binary {
                        op,
                        left: Box::new(expr),
                        right: Box::new(right),
                    },
                );
            } else {
                break;
            }
        }
        Some(expr)
    }

    fn parse_factor(&mut self) -> Option<Expr> {
        let mut expr = self.parse_unary()?;
        loop {
            let op = if self.match_operator("*") {
                Some(BinaryOp::Multiply)
            } else if self.match_operator("/") {
                Some(BinaryOp::Divide)
            } else {
                None
            };

            if let Some(op) = op {
                let line = expr.line;
                let right = self.parse_unary()?;
                expr = self.make_expr(
                    line,
                    span_from_to(expr.span, right.span),
                    ExprKind::Binary {
                        op,
                        left: Box::new(expr),
                        right: Box::new(right),
                    },
                );
            } else {
                break;
            }
        }
        Some(expr)
    }

    fn parse_unary(&mut self) -> Option<Expr> {
        if self.match_word("not") {
            let line = self.previous_line_number();
            let inner = self.parse_unary()?;
            return Some(self.make_expr(
                line,
                span_from_to(self.previous_span(), inner.span),
                ExprKind::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(inner),
                },
            ));
        }

        if self.match_operator("-") {
            let line = self.previous_line_number();
            let inner = self.parse_unary()?;
            return Some(self.make_expr(
                line,
                span_from_to(self.previous_span(), inner.span),
                ExprKind::Unary {
                    op: UnaryOp::Negate,
                    expr: Box::new(inner),
                },
            ));
        }

        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Option<Expr> {
        let mut expr = self.parse_primary()?;

        loop {
            if self.match_symbol('(') {
                let line = expr.line;
                let arguments = self.parse_argument_list()?;
                expr = self.make_expr(
                    line,
                    span_from_to(expr.span, self.previous_span()),
                    ExprKind::Call {
                        callee: Box::new(expr),
                        arguments,
                    },
                );
                continue;
            }

            if self.match_symbol('.') {
                let line = expr.line;
                let (member, member_span) = self.expect_identifier_with_span()?;
                expr = self.make_expr(
                    line,
                    span_from_to(expr.span, member_span),
                    ExprKind::Member {
                        base: Box::new(expr),
                        member,
                    },
                );
                continue;
            }

            if self.match_symbol('[') {
                let line = expr.line;
                let index = self.parse_expression()?;
                self.expect_symbol(']');
                expr = self.make_expr(
                    line,
                    span_from_to(expr.span, self.previous_span()),
                    ExprKind::Index {
                        base: Box::new(expr),
                        index: Box::new(index),
                    },
                );
                continue;
            }

            break;
        }

        if let ExprKind::Member { base, member } = &expr.kind {
            if let ExprKind::Name(enum_name) = &base.kind {
                if self.is_expression_start() {
                    let payload = self.parse_unary()?;
                    let line = expr.line;
                    expr = self.make_expr(
                        line,
                        span_from_to(expr.span, payload.span),
                        ExprKind::EnumValue {
                            enum_name: enum_name.clone(),
                            type_arguments: Vec::new(),
                            variant_name: member.clone(),
                            payload: Some(Box::new(payload)),
                        },
                    );
                }
            }
        }

        Some(expr)
    }

    fn parse_primary(&mut self) -> Option<Expr> {
        if self.match_symbol('(') {
            let expr = self.parse_expression()?;
            self.expect_symbol(')');
            return Some(expr);
        }

        if self.match_symbol('[') {
            let start_span = self.previous_span();
            return self.parse_list_literal(start_span);
        }

        if self.match_symbol('{') {
            let start_span = self.previous_span();
            return self.parse_map_literal(start_span);
        }

        match self.current_kind().clone() {
            TokenKind::Integer(value) => {
                let span = self.current_span();
                let line = span.start.line;
                self.bump();
                return Some(self.make_expr(
                    line,
                    span,
                    ExprKind::Integer(value.parse().unwrap_or_default()),
                ));
            }
            TokenKind::Decimal(value) => {
                let span = self.current_span();
                let line = span.start.line;
                self.bump();
                return Some(self.make_expr(line, span, ExprKind::Decimal(value)));
            }
            TokenKind::Text(value) => {
                let span = self.current_span();
                let line = span.start.line;
                self.bump();
                return Some(self.make_expr(line, span, ExprKind::Text(value)));
            }
            TokenKind::Word(word) if word == "true" => {
                let span = self.current_span();
                let line = span.start.line;
                self.bump();
                return Some(self.make_expr(line, span, ExprKind::Boolean(true)));
            }
            TokenKind::Word(word) if word == "false" => {
                let span = self.current_span();
                let line = span.start.line;
                self.bump();
                return Some(self.make_expr(line, span, ExprKind::Boolean(false)));
            }
            TokenKind::Word(word) if word == "none" => {
                let span = self.current_span();
                let line = span.start.line;
                self.bump();
                return Some(self.make_expr(line, span, ExprKind::None));
            }
            TokenKind::Word(word) if word == "some" => {
                let keyword_span = self.current_span();
                let line = keyword_span.start.line;
                self.bump();
                let inner = self.parse_unary()?;
                return Some(self.make_expr(
                    line,
                    span_from_to(keyword_span, inner.span),
                    ExprKind::Some(Box::new(inner)),
                ));
            }
            TokenKind::Word(word) if word == "ok" => {
                let keyword_span = self.current_span();
                let line = keyword_span.start.line;
                self.bump();
                let inner = self.parse_unary()?;
                return Some(self.make_expr(
                    line,
                    span_from_to(keyword_span, inner.span),
                    ExprKind::Ok(Box::new(inner)),
                ));
            }
            TokenKind::Word(word) if word == "error" => {
                let keyword_span = self.current_span();
                let line = keyword_span.start.line;
                self.bump();
                let inner = self.parse_unary()?;
                return Some(self.make_expr(
                    line,
                    span_from_to(keyword_span, inner.span),
                    ExprKind::Error(Box::new(inner)),
                ));
            }
            TokenKind::Word(_) => {
                let (name, name_span) = self.expect_identifier_with_span()?;
                let line = name_span.start.line;
                let type_arguments = self.parse_type_arguments()?;
                if self.match_word("with") {
                    let fields = self.parse_record_fields()?;
                    return Some(self.make_expr(
                        line,
                        span_from_to(
                            name_span,
                            fields.last().map(|field| field.span).unwrap_or(self.previous_span()),
                        ),
                        ExprKind::RecordLiteral {
                            type_name: name,
                            type_arguments,
                            fields,
                        },
                    ));
                }
                if !type_arguments.is_empty() {
                    self.push_current("generic type application is only allowed in type positions and record construction");
                    return None;
                }
                return Some(self.make_expr(line, name_span, ExprKind::Name(name)));
            }
            _ => {}
        }

        self.push_current("expected expression");
        None
    }

    fn parse_record_fields(&mut self) -> Option<Vec<RecordFieldValue>> {
        let mut fields = Vec::new();
        self.skip_optional_separators();

        while !self.is_eof() && !self.is_record_field_terminator() {
            let (name, name_span) = self.expect_identifier_with_span()?;
            let line = name_span.start.line;
            self.expect_operator("=");
            let value = self.parse_expression()?;
            fields.push(RecordFieldValue {
                line,
                span: span_from_to(name_span, value.span),
                name,
                value,
            });

            if self.match_symbol(',') {
                self.skip_optional_separators();
                continue;
            }

            let separated = self.consume_newlines_or_comments();
            if !separated {
                break;
            }
        }

        Some(fields)
    }

    fn parse_list_literal(&mut self, start_span: SourceSpan) -> Option<Expr> {
        let line = start_span.start.line;
        let mut items = Vec::new();
        self.skip_optional_separators();

        if self.match_symbol(']') {
            return Some(self.make_expr(
                line,
                span_from_to(start_span, self.previous_span()),
                ExprKind::List(items),
            ));
        }

        loop {
            items.push(self.parse_expression()?);
            self.skip_optional_separators();
            if self.match_symbol(']') {
                break;
            }
            self.expect_symbol(',');
            self.skip_optional_separators();
        }

        Some(self.make_expr(
            line,
            span_from_to(start_span, self.previous_span()),
            ExprKind::List(items),
        ))
    }

    fn parse_map_literal(&mut self, start_span: SourceSpan) -> Option<Expr> {
        let line = start_span.start.line;
        let mut entries = Vec::new();
        self.skip_optional_separators();

        if self.match_symbol('}') {
            return Some(self.make_expr(
                line,
                span_from_to(start_span, self.previous_span()),
                ExprKind::Map(entries),
            ));
        }

        loop {
            let key = self.parse_expression()?;
            let entry_line = key.line;
            self.expect_symbol(':');
            let value = self.parse_expression()?;
            entries.push(MapEntryExpr {
                line: entry_line,
                span: span_from_to(key.span, value.span),
                key,
                value,
            });
            self.skip_optional_separators();
            if self.match_symbol('}') {
                break;
            }
            self.expect_symbol(',');
            self.skip_optional_separators();
        }

        Some(self.make_expr(
            line,
            span_from_to(start_span, self.previous_span()),
            ExprKind::Map(entries),
        ))
    }

    fn parse_argument_list(&mut self) -> Option<Vec<Expr>> {
        let mut arguments = Vec::new();
        self.skip_optional_separators();
        if self.match_symbol(')') {
            return Some(arguments);
        }

        loop {
            arguments.push(self.parse_expression()?);
            self.skip_optional_separators();
            if self.match_symbol(')') {
                break;
            }
            self.expect_symbol(',');
            self.skip_optional_separators();
        }

        Some(arguments)
    }

    fn parse_type(&mut self) -> Option<TypeExpr> {
        if self.match_symbol('(') {
            let ty = self.parse_type()?;
            self.expect_symbol(')');
            return Some(ty);
        }

        if self.match_word("list") {
            let start_span = self.previous_span();
            self.expect_word("of");
            let item = self.parse_type()?;
            return Some(TypeExpr {
                line: start_span.start.line,
                span: span_from_to(start_span, item.span),
                kind: TypeExprKind::List(Box::new(item)),
            });
        }

        if self.match_word("map") {
            let start_span = self.previous_span();
            self.expect_word("of");
            let key = self.parse_type()?;
            self.expect_word("to");
            let value = self.parse_type()?;
            return Some(TypeExpr {
                line: start_span.start.line,
                span: span_from_to(start_span, value.span),
                kind: TypeExprKind::Map(Box::new(key), Box::new(value)),
            });
        }

        if self.match_word("optional") {
            let start_span = self.previous_span();
            let inner = self.parse_type()?;
            return Some(TypeExpr {
                line: start_span.start.line,
                span: span_from_to(start_span, inner.span),
                kind: TypeExprKind::Optional(Box::new(inner)),
            });
        }

        if self.match_word("result") {
            let start_span = self.previous_span();
            self.expect_word("of");
            let ok = self.parse_type()?;
            self.expect_word("or");
            let error = self.parse_type()?;
            return Some(TypeExpr {
                line: start_span.start.line,
                span: span_from_to(start_span, error.span),
                kind: TypeExprKind::Result(Box::new(ok), Box::new(error)),
            });
        }

        if self.match_word("integer") {
            let span = self.previous_span();
            return Some(TypeExpr {
                line: span.start.line,
                span,
                kind: TypeExprKind::Primitive(PrimitiveType::Integer),
            });
        }
        if self.match_word("decimal") {
            let span = self.previous_span();
            return Some(TypeExpr {
                line: span.start.line,
                span,
                kind: TypeExprKind::Primitive(PrimitiveType::Decimal),
            });
        }
        if self.match_word("boolean") {
            let span = self.previous_span();
            return Some(TypeExpr {
                line: span.start.line,
                span,
                kind: TypeExprKind::Primitive(PrimitiveType::Boolean),
            });
        }
        if self.match_word("text") {
            let span = self.previous_span();
            return Some(TypeExpr {
                line: span.start.line,
                span,
                kind: TypeExprKind::Primitive(PrimitiveType::Text),
            });
        }
        if self.match_word("nothing") {
            let span = self.previous_span();
            return Some(TypeExpr {
                line: span.start.line,
                span,
                kind: TypeExprKind::Primitive(PrimitiveType::Nothing),
            });
        }

        self.parse_qualified_name_with_span().and_then(|(name, span)| {
            let arguments = self.parse_type_arguments()?;
            let end_span = if arguments.is_empty() {
                span
            } else {
                arguments.last().map(|arg| arg.span).unwrap_or(span)
            };
            Some(TypeExpr {
                line: span.start.line,
                span: span_from_to(span, end_span),
                kind: TypeExprKind::Named { name, arguments },
            })
        })
    }

    fn parse_qualified_name(&mut self) -> Option<QualifiedName> {
        self.parse_qualified_name_with_span().map(|(name, _)| name)
    }

    fn parse_qualified_name_with_span(&mut self) -> Option<(QualifiedName, SourceSpan)> {
        let (first, start_span) = self.expect_identifier_with_span()?;
        let mut parts = vec![first];
        let mut end_span = start_span;

        while self.match_symbol('.') {
            let (next, next_span) = self.expect_identifier_with_span()?;
            parts.push(next);
            end_span = next_span;
        }

        Some((QualifiedName(parts), span_from_to(start_span, end_span)))
    }

    fn expect_identifier(&mut self) -> Option<String> {
        self.expect_identifier_with_span().map(|(word, _)| word)
    }

    fn expect_identifier_with_span(&mut self) -> Option<(String, SourceSpan)> {
        match self.current_kind().clone() {
            TokenKind::Word(word) => {
                let span = self.current_span();
                self.bump();
                Some((word, span))
            }
            _ => {
                self.push_current("expected identifier");
                None
            }
        }
    }

    fn expect_word(&mut self, word: &str) -> bool {
        if self.match_word(word) {
            true
        } else {
            self.push_current(format!("expected `{word}`"));
            false
        }
    }

    fn expect_symbol(&mut self, symbol: char) -> bool {
        if self.match_symbol(symbol) {
            true
        } else {
            self.push_current(format!("expected `{symbol}`"));
            false
        }
    }

    fn expect_operator(&mut self, operator: &str) -> bool {
        if self.match_operator(operator) {
            true
        } else {
            self.push_current(format!("expected `{operator}`"));
            false
        }
    }

    fn check_word(&self, word: &str) -> bool {
        matches!(self.current_kind(), TokenKind::Word(value) if value == word)
    }

    fn match_word(&mut self, word: &str) -> bool {
        if self.check_word(word) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn check_symbol(&self, symbol: char) -> bool {
        matches!(self.current_kind(), TokenKind::Symbol(value) if *value == symbol)
    }

    fn match_symbol(&mut self, symbol: char) -> bool {
        if self.check_symbol(symbol) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn match_operator(&mut self, operator: &str) -> bool {
        if matches!(self.current_kind(), TokenKind::Operator(value) if *value == operator) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn check_newline(&self) -> bool {
        matches!(self.current_kind(), TokenKind::Newline)
    }

    fn is_expression_start(&self) -> bool {
        match self.current_kind() {
            TokenKind::Integer(_)
            | TokenKind::Decimal(_)
            | TokenKind::Text(_)
            | TokenKind::Word(_)
            | TokenKind::Symbol('(')
            | TokenKind::Symbol('[')
            | TokenKind::Symbol('{') => true,
            TokenKind::Operator(value) if *value == "-" => true,
            _ => false,
        }
    }

    fn current_kind(&self) -> &TokenKind {
        &self.tokens[self.index].kind
    }

    fn previous_line_number(&self) -> usize {
        self.previous_span().start.line
    }

    fn current_span(&self) -> SourceSpan {
        self.tokens[self.index].span
    }

    fn previous_span(&self) -> SourceSpan {
        let index = self.index.saturating_sub(1);
        self.tokens[index].span
    }

    fn bump(&mut self) {
        if !self.is_eof() {
            self.index += 1;
        }
    }

    fn is_eof(&self) -> bool {
        matches!(self.current_kind(), TokenKind::Eof)
    }

    fn skip_optional_separators(&mut self) {
        self.consume_newlines_or_comments();
    }

    fn skip_separators(&mut self) {
        self.consume_newlines_or_comments();
    }

    fn consume_newlines_or_comments(&mut self) -> bool {
        let mut consumed = false;

        loop {
            if self.match_newline() {
                consumed = true;
                continue;
            }

            if self.check_word("note") {
                consumed = true;
                self.skip_comment_line();
                continue;
            }

            break;
        }

        consumed
    }

    fn skip_required_separator(&mut self, message: &str) {
        if !self.consume_newlines_or_comments() {
            self.push_current(message);
        }
    }

    fn match_newline(&mut self) -> bool {
        if self.check_newline() {
            self.bump();
            true
        } else {
            false
        }
    }

    fn skip_comment_line(&mut self) {
        while !self.is_eof() && !self.check_newline() {
            self.bump();
        }
        self.match_newline();
    }

    fn is_record_field_terminator(&self) -> bool {
        self.check_word("end")
            || self.check_word("else")
            || self.check_symbol(')')
            || self.check_symbol(']')
            || self.check_symbol('}')
            || self.check_symbol(',')
            || self.is_eof()
    }

    fn push_current(&mut self, message: impl Into<String>) {
        self.diagnostics
            .push(Diagnostic::at_span(message, self.current_span()));
    }

    fn make_expr(&self, line: usize, span: SourceSpan, kind: ExprKind) -> Expr {
        Expr { line, span, kind }
    }
}

fn span_from_to(start: SourceSpan, end: SourceSpan) -> SourceSpan {
    SourceSpan {
        start: start.start,
        end: end.end,
    }
}

fn block_end_span(block: &Block) -> Option<SourceSpan> {
    block.statements.last().map(|statement| match statement {
        Stmt::Let { span, .. }
        | Stmt::Set { span, .. }
        | Stmt::If { span, .. }
        | Stmt::While { span, .. }
        | Stmt::ForEach { span, .. }
        | Stmt::Return { span, .. }
        | Stmt::Match { span, .. }
        | Stmt::Expr { span, .. } => *span,
    })
}

#[cfg(test)]
mod tests {
    use super::parse_source;
    use crustacean_ast::{Decl, ExprKind, Stmt, TypeExprKind};
    use crustacean_source::SourceFile;

    #[test]
    fn parses_function_signature_and_body() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.hello

export define function greet
    given name as text
    return text
begin
    return "Hello, " + name
end
"#,
        );

        let result = parse_source(&source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        assert_eq!(result.program.declarations.len(), 1);

        let Decl::Function(function) = &result.program.declarations[0] else {
            panic!("expected function declaration");
        };

        assert_eq!(function.name, "greet");
        assert!(function.exported);
        assert_eq!(function.parameters.len(), 1);
        assert!(matches!(function.parameters[0].ty.kind, TypeExprKind::Primitive(_)));

        let [Stmt::Return { value: Some(expr), .. }] = &function.body.statements[..] else {
            panic!("expected binary return expression");
        };
        assert!(matches!(expr.kind, ExprKind::Binary { .. }));
    }

    #[test]
    fn parses_alias_use_alias_and_inferred_let() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.v0_2

use examples.math as math

define scoreMap as alias of map of text to integer

define function displayScore
    given scores as scoreMap
    and name as text
    return integer
begin
    let maybeScore = get(scores, name)
    return valueOr(maybeScore, 0)
end
"#,
        );

        let result = parse_source(&source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        assert_eq!(result.program.uses.len(), 1);
        assert_eq!(result.program.uses[0].alias.as_deref(), Some("math"));
        assert!(matches!(result.program.declarations[0], Decl::Alias(_)));

        let Decl::Function(function) = &result.program.declarations[1] else {
            panic!("expected function declaration");
        };

        let [Stmt::Let { ty, .. }, Stmt::Return { .. }] = &function.body.statements[..] else {
            panic!("expected inferred let followed by return");
        };
        assert!(ty.is_none(), "expected inferred let type to be omitted");
    }

    #[test]
    fn parses_v0_3_generics_exposing_and_match() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.v0_3

use app.math exposing add, subtract

define function first of T
    given items as list of T
    return optional T
begin
    return get(items, 0)
end

define authResult as enum with
    success integer
    invalidPassword
    lockedOut text
end

define function authCode
    given auth as authResult
    return integer
begin
    match auth
        when success userId then
            return userId
        when invalidPassword then
            return 0
        when lockedOut reason then
            return 0
    end
end
"#,
        );

        let result = parse_source(&source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        assert_eq!(result.program.uses[0].exposing, vec!["add", "subtract"]);

        let Decl::Function(first) = &result.program.declarations[0] else {
            panic!("expected generic function");
        };
        assert_eq!(first.type_params, vec!["T"]);

        let Decl::Enum(auth_result) = &result.program.declarations[1] else {
            panic!("expected tagged enum");
        };
        assert!(matches!(auth_result.variants[0].payload_type, Some(_)));
        assert!(auth_result.variants[1].payload_type.is_none());

        let Decl::Function(auth_code) = &result.program.declarations[2] else {
            panic!("expected function with match");
        };
        let [Stmt::Match { arms, .. }] = &auth_code.body.statements[..] else {
            panic!("expected match statement");
        };
        assert_eq!(arms.len(), 3);
    }
}
