use crustacean_ast::{
    BinaryOp, Block, CollectionAccessKind, Decl, EnumDecl, EnumVariantDecl, Expr, ExprKind,
    ExternalBindingDecl, FieldDecl, FunctionDecl, MapEntryExpr, MatchArm, MatchPattern,
    MatchPatternKind, ParamDecl, PrimitiveType, Program, QualifiedName, RecordDecl,
    RecordFieldValue, Stmt, TypeAliasDecl, TypeExpr, TypeExprKind, UnaryOp, UseDecl,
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
        if self.match_word("function") {
            let function_span = self.previous_span();
            return self.parse_canonical_function(function_span).map(Decl::Function);
        }

        let export_span = if self.match_word("export") {
            Some(self.previous_span())
        } else {
            None
        };
        if !self.match_word("define") {
            if export_span.is_some() {
                self.push_current("expected `define` after `export`");
            }
            return None;
        }
        let define_span = self.previous_span();

        if self.match_word("function") {
            let function_span = self.previous_span();
            let legacy_span = span_from_to(export_span.unwrap_or(define_span), function_span);
            self.push_span(
                "deprecated function declaration syntax; use `function <name>` with `visibility`, `parameter`, and `returns` lines",
                legacy_span,
            );
            return self.parse_legacy_function(export_span.is_some()).map(Decl::Function);
        }

        let (name, name_span) = self.expect_identifier_with_span()?;
        let type_params = self.parse_decl_type_params()?;
        self.expect_word("as");

        if self.match_word("record") {
            return self
                .parse_record(export_span.is_some(), name, name_span, type_params)
                .map(Decl::Record);
        }

        if self.match_word("enum") {
            return self
                .parse_enum(export_span.is_some(), name, name_span, type_params)
                .map(Decl::Enum);
        }

        if self.match_word("alias") {
            return self
                .parse_alias(export_span.is_some(), name, name_span, type_params)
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

    fn parse_canonical_function(&mut self, function_span: SourceSpan) -> Option<FunctionDecl> {
        let (name, name_span) = self.expect_identifier_with_span()?;
        let type_params = self.parse_decl_type_params()?;
        let line = name_span.start.line;
        let mut exported = false;
        let mut is_pure = false;
        let mut runs_asynchronously = false;
        let mut external_binding = None;
        let mut saw_visibility = false;
        let mut parameters = Vec::new();
        let mut return_type = None;
        self.skip_separators();

        while !self.is_eof() && !self.check_word("begin") && !self.check_word("end") {
            if self.match_word("visibility") {
                if saw_visibility {
                    self.push_span(
                        "duplicate `visibility` clause in function declaration",
                        self.previous_span(),
                    );
                }
                saw_visibility = true;
                if self.match_word("public") {
                    exported = true;
                } else if self.match_word("private") {
                    exported = false;
                } else {
                    self.push_current("expected `public` or `private` after `visibility`");
                }
            } else if self.match_word("runs") {
                self.expect_word("asynchronously");
                runs_asynchronously = true;
            } else if self.match_word("effects") {
                if self.match_word("pure") {
                    is_pure = true;
                } else {
                    self.push_current("expected `pure` after `effects`");
                }
            } else if self.match_word("external") {
                self.expect_word("binding");
                if external_binding.is_some() {
                    self.push_span(
                        "duplicate `external binding` clause in function declaration",
                        self.previous_span(),
                    );
                }
                if let Some((path, path_span)) = self.parse_qualified_name_with_span() {
                    external_binding = Some(ExternalBindingDecl {
                        line: path_span.start.line,
                        span: path_span,
                        path,
                    });
                }
            } else if self.match_word("parameter") {
                parameters.push(self.parse_parameter_decl()?);
            } else if self.match_word("returns") {
                if return_type.is_some() {
                    self.push_span(
                        "duplicate `returns` clause in function declaration",
                        self.previous_span(),
                    );
                }
                return_type = Some(self.parse_type()?);
            } else {
                self.push_current(
                    "expected `visibility`, `effects pure`, `runs asynchronously`, `external binding`, `parameter`, `returns`, `begin`, or `end` in function declaration",
                );
                self.bump();
            }

            if !self.check_word("begin") && !self.check_word("end") {
                self.skip_required_separator("function declaration clauses must be separated");
            }
        }

        if !saw_visibility {
            self.push_span(
                "function declaration should include `visibility public` or `visibility private`",
                function_span,
            );
        }

        let return_type = return_type.unwrap_or_else(|| {
            self.push_span(
                "function declaration must include a `returns <type>` clause",
                function_span,
            );
            self.make_type_expr(
                name_span.start.line,
                name_span,
                TypeExprKind::Primitive(PrimitiveType::Nothing),
            )
        });

        let body = if external_binding.is_some() {
            if is_pure {
                self.push_span(
                    "external functions may not declare `effects pure` in the first interop slice",
                    function_span,
                );
            }
            if runs_asynchronously {
                self.push_span(
                    "external functions may not declare `runs asynchronously` in the first interop slice",
                    function_span,
                );
            }
            Block {
                statements: Vec::new(),
            }
        } else {
            self.expect_word("begin");
            self.parse_block_until(&["end"])?
        };
        self.expect_word("end");

        Some(FunctionDecl {
            line,
            span: span_from_to(name_span, self.previous_span()),
            name,
            exported,
            is_pure,
            runs_asynchronously,
            external_binding,
            type_params,
            parameters,
            return_type,
            body,
        })
    }

    fn parse_legacy_function(&mut self, exported: bool) -> Option<FunctionDecl> {
        let (name, name_span) = self.expect_identifier_with_span()?;
        let type_params = self.parse_decl_type_params()?;
        let line = name_span.start.line;
        self.skip_separators();
        self.expect_word("given");
        self.push_span(
            "deprecated parameter declaration syntax; use one `parameter <name> as <type>` line per parameter",
            self.previous_span(),
        );
        let parameters = self.parse_legacy_parameters()?;
        self.skip_separators();
        self.expect_word("return");
        self.push_span(
            "deprecated declaration-time `return`; use `returns <type>` in function declarations",
            self.previous_span(),
        );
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
            is_pure: false,
            runs_asynchronously: false,
            external_binding: None,
            type_params,
            parameters,
            return_type,
            body,
        })
    }

    fn parse_parameter_decl(&mut self) -> Option<ParamDecl> {
        let (name, name_span) = self.expect_identifier_with_span()?;
        let line = name_span.start.line;
        self.expect_word("as");
        let ty = self.parse_type()?;
        Some(ParamDecl {
            line,
            span: span_from_to(name_span, ty.span),
            name,
            ty,
        })
    }

    fn parse_legacy_parameters(&mut self) -> Option<Vec<ParamDecl>> {
        let mut parameters = Vec::new();

        loop {
            self.skip_separators();
            parameters.push(self.parse_parameter_decl()?);
            self.skip_separators();

            if !self.match_word("and") {
                break;
            }
            self.push_span(
                "deprecated parameter continuation syntax; repeat full `parameter <name> as <type>` lines instead of using `and`",
                self.previous_span(),
            );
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

        if self.match_word("any") {
            return Some(MatchPattern {
                line,
                span: start,
                kind: MatchPatternKind::Wildcard,
            });
        }

        if self.match_word("true") {
            return Some(MatchPattern {
                line,
                span: start,
                kind: MatchPatternKind::Boolean(true),
            });
        }

        if self.match_word("false") {
            return Some(MatchPattern {
                line,
                span: start,
                kind: MatchPatternKind::Boolean(false),
            });
        }

        match self.current_kind().clone() {
            TokenKind::Integer(value) => {
                self.bump();
                return Some(MatchPattern {
                    line,
                    span: self.previous_span(),
                    kind: MatchPatternKind::Integer(value.parse().unwrap_or_default()),
                });
            }
            TokenKind::Decimal(value) => {
                self.bump();
                return Some(MatchPattern {
                    line,
                    span: self.previous_span(),
                    kind: MatchPatternKind::Decimal(value),
                });
            }
            TokenKind::Text(value) => {
                self.bump();
                return Some(MatchPattern {
                    line,
                    span: self.previous_span(),
                    kind: MatchPatternKind::Text(value),
                });
            }
            _ => {}
        }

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
            if self.check_word("value")
                && (self.check_word_at(1, "in")
                    || self.check_word_at(1, "at")
                    || self.check_word_at(1, "for"))
            {
                self.bump();
                return self.parse_collection_set(set_span, line);
            }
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
        if self.match_word("wait") {
            let start = self.previous_span();
            let line = start.start.line;
            self.expect_word("for");
            let inner = self.parse_unary()?;
            return Some(self.make_expr(
                line,
                span_from_to(start, inner.span),
                ExprKind::Wait {
                    expr: Box::new(inner),
                },
            ));
        }

        if self.match_word("call") {
            let start = self.previous_span();
            return self.parse_call_expression(start, false);
        }

        if self.match_word("start") {
            let start = self.previous_span();
            self.push_span(
                "deprecated async invocation syntax; use `call <function> ... asynchronously`",
                start,
            );
            return self.parse_call_expression(start, true);
        }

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
            if self.match_word("with") {
                let line = expr.line;
                let arguments = self.parse_with_argument_list()?;
                self.push_span(
                    "deprecated bare call syntax; use `call <function> with ...`",
                    span_from_to(expr.span, self.previous_span()),
                );
                expr = self.make_expr(
                    line,
                    span_from_to(expr.span, self.previous_span()),
                    ExprKind::Call {
                        callee: Box::new(expr),
                        arguments,
                        asynchronously: false,
                    },
                );
                continue;
            }

            if self.match_symbol('(') {
                let line = expr.line;
                let arguments = self.parse_argument_list()?;
                self.push_span(
                    "deprecated call syntax; use `call <function> with ...`",
                    span_from_to(expr.span, self.previous_span()),
                );
                expr = self.make_expr(
                    line,
                    span_from_to(expr.span, self.previous_span()),
                    ExprKind::Call {
                        callee: Box::new(expr),
                        arguments,
                        asynchronously: false,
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
                        access: CollectionAccessKind::Unknown,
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

    fn parse_call_expression(
        &mut self,
        start_span: SourceSpan,
        default_async: bool,
    ) -> Option<Expr> {
        let mut callee = self.parse_primary()?;

        loop {
            if self.match_symbol('.') {
                let line = callee.line;
                let (member, member_span) = self.expect_identifier_with_span()?;
                callee = self.make_expr(
                    line,
                    span_from_to(callee.span, member_span),
                    ExprKind::Member {
                        base: Box::new(callee),
                        member,
                    },
                );
                continue;
            }
            break;
        }

        let arguments = if self.match_word("with") {
            self.parse_with_argument_list()?
        } else {
            Vec::new()
        };
        let asynchronously = if self.match_word("asynchronously") {
            true
        } else {
            default_async
        };
        let end_span = if arguments.is_empty() && !asynchronously {
            callee.span
        } else {
            self.previous_span()
        };
        Some(self.make_expr(
            start_span.start.line,
            span_from_to(start_span, end_span),
            ExprKind::Call {
                callee: Box::new(callee),
                arguments,
                asynchronously,
            },
        ))
    }

    fn parse_lambda_expression(&mut self, function_span: SourceSpan) -> Option<Expr> {
        let mut parameters = Vec::new();
        let mut return_type = None;
        self.skip_separators();

        while !self.is_eof() && !self.check_word("begin") {
            if self.match_word("parameter") {
                parameters.push(self.parse_parameter_decl()?);
            } else if self.match_word("returns") {
                if return_type.is_some() {
                    self.push_span(
                        "duplicate `returns` clause in lambda expression",
                        self.previous_span(),
                    );
                }
                return_type = Some(self.parse_type()?);
            } else {
                self.push_current(
                    "expected `parameter`, `returns`, or `begin` in lambda expression",
                );
                self.bump();
            }

            if !self.check_word("begin") {
                self.skip_required_separator("lambda clauses must be separated");
            }
        }

        let return_type = return_type.unwrap_or_else(|| {
            self.push_span(
                "lambda expression must include a `returns <type>` clause",
                function_span,
            );
            self.make_type_expr(
                function_span.start.line,
                function_span,
                TypeExprKind::Primitive(PrimitiveType::Nothing),
            )
        });

        self.expect_word("begin");
        self.skip_separators();
        let body = self.parse_expression()?;
        self.skip_separators();
        self.expect_word("end");

        Some(self.make_expr(
            function_span.start.line,
            span_from_to(function_span, self.previous_span()),
            ExprKind::Lambda {
                parameters,
                return_type,
                body: Box::new(body),
            },
        ))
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

        if self.match_word("list") {
            let start_span = self.previous_span();
            return self.parse_list_block_literal(start_span);
        }

        if self.match_word("map") {
            let start_span = self.previous_span();
            return self.parse_map_block_literal(start_span);
        }

        if self.match_word("pair") {
            let start_span = self.previous_span();
            return self.parse_pair_block_literal(start_span);
        }

        if self.match_word("function") {
            let start_span = self.previous_span();
            return self.parse_lambda_expression(start_span);
        }

        if self.check_word("value")
            && (self.check_word_at(1, "in")
                || self.check_word_at(1, "at")
                || self.check_word_at(1, "for"))
        {
            self.bump();
            let start_span = self.previous_span();
            return self.parse_value_lookup(start_span);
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
                if self.check_word("with") && self.record_literal_follows_with() {
                    self.bump();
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

    fn parse_list_block_literal(&mut self, start_span: SourceSpan) -> Option<Expr> {
        let line = start_span.start.line;
        let mut items = Vec::new();
        self.skip_optional_separators();
        self.expect_word("begin");
        self.skip_required_separator("list block entries must start on a new line");

        while !self.is_eof() && !self.check_word("end") {
            self.skip_separators();
            if self.check_word("end") {
                break;
            }

            self.expect_word("value");
            let item = self.parse_expression()?;
            items.push(item);
            self.skip_required_separator("list block entries must be separated");
        }

        self.expect_word("end");
        Some(self.make_expr(
            line,
            span_from_to(start_span, self.previous_span()),
            ExprKind::List(items),
        ))
    }

    fn parse_pair_block_literal(&mut self, start_span: SourceSpan) -> Option<Expr> {
        let line = start_span.start.line;
        self.skip_optional_separators();
        self.expect_word("begin");
        self.skip_required_separator("pair block entries must start on a new line");
        self.expect_word("first");
        let first = self.parse_expression()?;
        self.skip_required_separator("pair block entries must be separated");
        self.expect_word("second");
        let second = self.parse_expression()?;
        self.skip_optional_separators();
        self.expect_word("end");
        Some(self.make_expr(
            line,
            span_from_to(start_span, self.previous_span()),
            ExprKind::Pair {
                first: Box::new(first),
                second: Box::new(second),
            },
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

    fn parse_map_block_literal(&mut self, start_span: SourceSpan) -> Option<Expr> {
        let line = start_span.start.line;
        let mut entries = Vec::new();
        self.skip_optional_separators();
        self.expect_word("begin");
        self.skip_required_separator("map block entries must start on a new line");

        while !self.is_eof() && !self.check_word("end") {
            self.skip_separators();
            if self.check_word("end") {
                break;
            }

            let key_span = self.current_span();
            self.expect_word("key");
            let key = self.parse_expression()?;
            self.expect_word("value");
            let value = self.parse_expression()?;
            entries.push(MapEntryExpr {
                line: key.line,
                span: span_from_to(key_span, value.span),
                key,
                value,
            });
            self.skip_required_separator("map block entries must be separated");
        }

        self.expect_word("end");
        Some(self.make_expr(
            line,
            span_from_to(start_span, self.previous_span()),
            ExprKind::Map(entries),
        ))
    }

    fn parse_value_lookup(&mut self, start_span: SourceSpan) -> Option<Expr> {
        let line = start_span.start.line;

        if self.match_word("in") {
            let base = self.parse_expression()?;
            if self.match_word("at") {
                self.expect_word("index");
                let index = self.parse_expression()?;
                return Some(self.make_expr(
                    line,
                    span_from_to(start_span, index.span),
                    ExprKind::Index {
                        base: Box::new(base),
                        index: Box::new(index),
                        access: CollectionAccessKind::AtIndex,
                    },
                ));
            }

            if self.match_word("for") {
                self.expect_word("key");
                let key = self.parse_expression()?;
                return Some(self.make_expr(
                    line,
                    span_from_to(start_span, key.span),
                    ExprKind::Index {
                        base: Box::new(base),
                        index: Box::new(key),
                        access: CollectionAccessKind::ForKey,
                    },
                ));
            }

            self.push_current("expected `at index` or `for key` after `value in <collection>`");
            return None;
        }

        if self.match_word("at") {
            let legacy_span = span_from_to(start_span, self.previous_span());
            self.expect_word("index");
            let index = self.parse_expression()?;
            self.expect_word("of");
            let base = self.parse_expression()?;
            self.push_span(
                "deprecated collection access syntax; use `value in <collection> at index <expression>`",
                legacy_span,
            );
            return Some(self.make_expr(
                line,
                span_from_to(start_span, base.span),
                ExprKind::Index {
                    base: Box::new(base),
                    index: Box::new(index),
                    access: CollectionAccessKind::AtIndex,
                },
            ));
        }

        if self.match_word("for") {
            let legacy_span = span_from_to(start_span, self.previous_span());
            self.expect_word("key");
            let key = self.parse_expression()?;
            self.expect_word("of");
            let base = self.parse_expression()?;
            self.push_span(
                "deprecated collection access syntax; use `value in <collection> for key <expression>`",
                legacy_span,
            );
            return Some(self.make_expr(
                line,
                span_from_to(start_span, base.span),
                ExprKind::Index {
                    base: Box::new(base),
                    index: Box::new(key),
                    access: CollectionAccessKind::ForKey,
                },
            ));
        }

        self.push_current("expected `in`, `at index`, or `for key` after `value`");
        None
    }

    fn parse_collection_set(&mut self, set_span: SourceSpan, line: usize) -> Option<Stmt> {
        if self.match_word("in") {
            let collection = self.parse_expression()?;
            if self.match_word("at") {
                self.expect_word("index");
                let index = self.parse_expression()?;
                self.expect_word("to");
                let value = self.parse_expression()?;
                return Some(Stmt::SetCollection {
                    line,
                    span: span_from_to(set_span, value.span),
                    collection,
                    access: CollectionAccessKind::AtIndex,
                    index,
                    value,
                });
            }

            if self.match_word("for") {
                self.expect_word("key");
                let index = self.parse_expression()?;
                self.expect_word("to");
                let value = self.parse_expression()?;
                return Some(Stmt::SetCollection {
                    line,
                    span: span_from_to(set_span, value.span),
                    collection,
                    access: CollectionAccessKind::ForKey,
                    index,
                    value,
                });
            }

            self.push_current("expected `at index` or `for key` after `set value in <collection>`");
            return None;
        }

        if self.match_word("at") {
            let legacy_span = span_from_to(set_span, self.previous_span());
            self.expect_word("index");
            let index = self.parse_expression()?;
            self.expect_word("of");
            let collection = self.parse_expression()?;
            self.expect_word("to");
            let value = self.parse_expression()?;
            self.push_span(
                "deprecated collection update syntax; use `set value in <collection> at index <expression> to <expression>`",
                legacy_span,
            );
            return Some(Stmt::SetCollection {
                line,
                span: span_from_to(set_span, value.span),
                collection,
                access: CollectionAccessKind::AtIndex,
                index,
                value,
            });
        }

        if self.match_word("for") {
            let legacy_span = span_from_to(set_span, self.previous_span());
            self.expect_word("key");
            let index = self.parse_expression()?;
            self.expect_word("of");
            let collection = self.parse_expression()?;
            self.expect_word("to");
            let value = self.parse_expression()?;
            self.push_span(
                "deprecated collection update syntax; use `set value in <collection> for key <expression> to <expression>`",
                legacy_span,
            );
            return Some(Stmt::SetCollection {
                line,
                span: span_from_to(set_span, value.span),
                collection,
                access: CollectionAccessKind::ForKey,
                index,
                value,
            });
        }

        self.push_current("expected `in`, `at index`, or `for key` after `set value`");
        None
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

    fn parse_with_argument_list(&mut self) -> Option<Vec<Expr>> {
        let mut arguments = Vec::new();
        self.skip_optional_separators();
        arguments.push(self.parse_expression()?);
        self.skip_optional_separators();
        while self.match_symbol(',') {
            self.skip_optional_separators();
            arguments.push(self.parse_expression()?);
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

        if self.match_word("function") {
            let start_span = self.previous_span();
            let mut parameters = Vec::new();
            if self.match_word("taking") && !self.check_word("returning") {
                parameters.push(self.parse_type()?);
                while self.match_word("and") {
                    parameters.push(self.parse_type()?);
                }
            }
            self.expect_word("returning");
            let return_type = self.parse_type()?;
            return Some(TypeExpr {
                line: start_span.start.line,
                span: span_from_to(start_span, return_type.span),
                kind: TypeExprKind::Function {
                    parameters,
                    return_type: Box::new(return_type),
                },
            });
        }

        if self.match_word("pair") {
            let start_span = self.previous_span();
            self.expect_word("of");
            let first = self.parse_type()?;
            self.expect_word("and");
            let second = self.parse_type()?;
            return Some(TypeExpr {
                line: start_span.start.line,
                span: span_from_to(start_span, second.span),
                kind: TypeExprKind::Pair(Box::new(first), Box::new(second)),
            });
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

        if self.match_word("task") {
            let start_span = self.previous_span();
            self.expect_word("of");
            let inner = self.parse_type()?;
            return Some(TypeExpr {
                line: start_span.start.line,
                span: span_from_to(start_span, inner.span),
                kind: TypeExprKind::Task(Box::new(inner)),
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

    fn check_word_at(&self, offset: usize, word: &str) -> bool {
        matches!(
            self.tokens.get(self.index + offset).map(|token| &token.kind),
            Some(TokenKind::Word(value)) if value == word
        )
    }

    fn record_literal_follows_with(&self) -> bool {
        let mut index = self.index + 1;
        while let Some(token) = self.tokens.get(index) {
            match &token.kind {
                TokenKind::Newline => {
                    index += 1;
                    continue;
                }
                TokenKind::Word(word) if word == "note" => {
                    index += 1;
                    while let Some(next) = self.tokens.get(index) {
                        index += 1;
                        if matches!(next.kind, TokenKind::Newline) {
                            break;
                        }
                    }
                    continue;
                }
                TokenKind::Word(_) => {
                    return matches!(
                        self.tokens.get(index + 1).map(|token| &token.kind),
                        Some(TokenKind::Operator(op)) if *op == "="
                    );
                }
                _ => return false,
            }
        }
        false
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

    fn push_span(&mut self, message: impl Into<String>, span: SourceSpan) {
        self.diagnostics.push(Diagnostic::at_span(message, span));
    }

    fn make_type_expr(&self, line: usize, span: SourceSpan, kind: TypeExprKind) -> TypeExpr {
        TypeExpr { line, span, kind }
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
        | Stmt::SetCollection { span, .. }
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
    use crustacean_ast::{CollectionAccessKind, Decl, ExprKind, Stmt, TypeExprKind};
    use crustacean_source::SourceFile;

    #[test]
    fn parses_function_signature_and_body() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.hello

function greet
    visibility public
    parameter name as text
    returns text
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

function displayScore
    visibility private
    parameter scores as scoreMap
    parameter name as text
    returns integer
begin
    let maybeScore = call get with scores, name
    return call valueOr with maybeScore, 0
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

function first of T
    visibility private
    parameter items as list of T
    returns optional T
begin
    return call get with items, 0
end

define authResult as enum with
    success integer
    invalidPassword
    lockedOut text
end

function authCode
    visibility private
    parameter auth as authResult
    returns integer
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

    #[test]
    fn parses_canonical_function_with_no_parameters_and_private_visibility() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.zero

function zero
    visibility private
    returns integer
begin
    return 0
end
"#,
        );

        let result = parse_source(&source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);

        let Decl::Function(function) = &result.program.declarations[0] else {
            panic!("expected function declaration");
        };

        assert_eq!(function.name, "zero");
        assert!(!function.exported);
        assert!(!function.is_pure);
        assert!(function.parameters.is_empty());
        assert!(matches!(function.return_type.kind, TypeExprKind::Primitive(_)));
    }

    #[test]
    fn parses_pure_function_clause() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.pure

function normalize
    visibility public
    effects pure
    parameter name as text
    returns text
begin
    return call trim with name
end
"#,
        );

        let result = parse_source(&source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);

        let Decl::Function(function) = &result.program.declarations[0] else {
            panic!("expected function declaration");
        };
        assert!(function.is_pure);
    }

    #[test]
    fn warns_for_legacy_function_syntax() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.legacy

export define function greet
    given name as text
    and suffix as text
    return text
begin
    return name + suffix
end
"#,
        );

        let result = parse_source(&source);
        assert_eq!(result.program.declarations.len(), 1);
        assert!(
            result
                .diagnostics
                .iter()
                .any(|diag| diag.message.contains("deprecated function declaration syntax")),
            "{:?}",
            result.diagnostics
        );
        assert!(
            result
                .diagnostics
                .iter()
                .any(|diag| diag.message.contains("deprecated parameter declaration syntax")),
            "{:?}",
            result.diagnostics
        );
        assert!(
            result
                .diagnostics
                .iter()
                .any(|diag| diag.message.contains("deprecated parameter continuation syntax")),
            "{:?}",
            result.diagnostics
        );
        assert!(
            result
                .diagnostics
                .iter()
                .any(|diag| diag.message.contains("deprecated declaration-time `return`")),
            "{:?}",
            result.diagnostics
        );
    }

    #[test]
    fn parses_collection_blocks_with_explicit_entry_keywords() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.collections

function build
    visibility private
    returns integer
begin
    let numbers as list of integer = list
    begin
        value 1
        value 2
        value 3
    end

    let scores as map of text to integer = map
    begin
        key "ada" value 10
        key "grace" value 9
    end

    return value in numbers at index 1
end
"#,
        );

        let result = parse_source(&source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);

        let Decl::Function(function) = &result.program.declarations[0] else {
            panic!("expected function declaration");
        };

        let [
            Stmt::Let { value: numbers, .. },
            Stmt::Let { value: scores, .. },
            Stmt::Return {
                value: Some(lookup),
                ..
            },
        ] = &function.body.statements[..]
        else {
            panic!("expected two lets and a return");
        };

        let ExprKind::List(items) = &numbers.kind else {
            panic!("expected list literal");
        };
        assert_eq!(items.len(), 3);

        let ExprKind::Map(entries) = &scores.kind else {
            panic!("expected map literal");
        };
        assert_eq!(entries.len(), 2);

        let ExprKind::Index { access, .. } = &lookup.kind else {
            panic!("expected collection lookup");
        };
        assert_eq!(*access, CollectionAccessKind::AtIndex);
    }

    #[test]
    fn parses_collection_lookup_phrases() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.lookup

function read
    visibility private
    parameter name as text
    returns integer
begin
    let numbers as list of integer = list
    begin
        value 1
    end
    let scores as map of text to integer = map
    begin
        key "ada" value 10
    end
    value in numbers at index 0
    value in scores for key "ada"
    return value in scores for key name
end
"#,
        );

        let result = parse_source(&source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);

        let Decl::Function(function) = &result.program.declarations[0] else {
            panic!("expected function declaration");
        };

        let [
            _,
            _,
            Stmt::Expr { expr: list_lookup, .. },
            Stmt::Expr { expr: map_literal_lookup, .. },
            Stmt::Return {
                value: Some(map_variable_lookup),
                ..
            },
        ] = &function.body.statements[..]
        else {
            panic!("expected lookup expressions");
        };

        let ExprKind::Index { access, .. } = &list_lookup.kind else {
            panic!("expected list lookup");
        };
        assert_eq!(*access, CollectionAccessKind::AtIndex);

        let ExprKind::Index { access, .. } = &map_literal_lookup.kind else {
            panic!("expected map literal key lookup");
        };
        assert_eq!(*access, CollectionAccessKind::ForKey);

        let ExprKind::Index { access, .. } = &map_variable_lookup.kind else {
            panic!("expected map variable key lookup");
        };
        assert_eq!(*access, CollectionAccessKind::ForKey);
    }

    #[test]
    fn parses_collection_update_phrases() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.update

function updateScore
    visibility public
    parameter name as text
    parameter score as integer
    returns integer
begin
    let numbers as list of integer = list
    begin
        value 1
        value 2
        value 3
    end
    let scores as map of text to integer = map
    begin
        key "ada" value 10
        key "grace" value 9
    end
    set value in numbers at index 1 to 99
    set value in scores for key "ada" to 11
    set value in scores for key name to score
    return value in scores for key name
end
"#,
        );

        let result = parse_source(&source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);

        let Decl::Function(function) = &result.program.declarations[0] else {
            panic!("expected function declaration");
        };

        let [
            _,
            _,
            Stmt::SetCollection { access: list_access, .. },
            Stmt::SetCollection { access: map_literal_access, .. },
            Stmt::SetCollection { access: map_variable_access, .. },
            Stmt::Return { .. },
        ] = &function.body.statements[..]
        else {
            panic!("expected collection update statements");
        };

        assert_eq!(*list_access, CollectionAccessKind::AtIndex);
        assert_eq!(*map_literal_access, CollectionAccessKind::ForKey);
        assert_eq!(*map_variable_access, CollectionAccessKind::ForKey);
    }

    #[test]
    fn warns_for_legacy_collection_update_phrases() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.update

function update
    visibility private
    returns integer
begin
    set value at index 1 of numbers to 99
    return 0
end
"#,
        );

        let result = parse_source(&source);
        assert!(
            result
                .diagnostics
                .iter()
                .any(|diag| diag.message.contains("deprecated collection update syntax")),
            "{:?}",
            result.diagnostics
        );
    }

    #[test]
    fn warns_for_legacy_collection_lookup_phrases() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.lookup

function read
    visibility private
    returns integer
begin
    return value at index 1 of numbers
end
"#,
        );

        let result = parse_source(&source);
        assert!(
            result
                .diagnostics
                .iter()
                .any(|diag| diag.message.contains("deprecated collection access syntax")),
            "{:?}",
            result.diagnostics
        );
    }

    #[test]
    fn parses_async_function_task_type_and_wait_call_expressions() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.async.lookup

function fetchScore
    visibility public
    runs asynchronously
    parameter name as text
    returns integer
begin
    return 10
end

function lookupScore
    visibility public
    parameter name as text
    returns integer
begin
    let pendingScore as task of integer = call fetchScore with name asynchronously
    return wait for pendingScore
end
"#,
        );

        let result = parse_source(&source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);

        let Decl::Function(fetch_score) = &result.program.declarations[0] else {
            panic!("expected async function declaration");
        };
        assert!(fetch_score.runs_asynchronously);

        let Decl::Function(lookup_score) = &result.program.declarations[1] else {
            panic!("expected lookup function declaration");
        };
        let [
            Stmt::Let {
                ty: Some(task_type),
                value: call_expr,
                ..
            },
            Stmt::Return {
                value: Some(wait_expr),
                ..
            },
        ] = &lookup_score.body.statements[..]
        else {
            panic!("expected let and return statements");
        };

        assert!(matches!(task_type.kind, TypeExprKind::Task(_)));
        assert!(matches!(
            call_expr.kind,
            ExprKind::Call {
                asynchronously: true,
                ..
            }
        ));
        assert!(matches!(wait_expr.kind, ExprKind::Wait { .. }));
    }

    #[test]
    fn parses_function_types_for_aliases_and_parameters() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.function_values

export define reducer as alias of function taking integer and integer returning integer

function apply
    visibility public
    parameter op as function taking integer and integer returning integer
    returns integer
begin
    return call op with 1, 2
end
"#,
        );

        let result = parse_source(&source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);

        let Decl::Alias(alias) = &result.program.declarations[0] else {
            panic!("expected alias declaration");
        };
        assert!(matches!(
            alias.target.kind,
            TypeExprKind::Function {
                ref parameters,
                return_type: _,
            } if parameters.len() == 2
        ));

        let Decl::Function(function) = &result.program.declarations[1] else {
            panic!("expected function declaration");
        };
        let TypeExprKind::Function {
            parameters,
            return_type,
        } = &function.parameters[0].ty.kind
        else {
            panic!("expected function type parameter");
        };
        assert_eq!(parameters.len(), 2);
        assert!(matches!(
            return_type.kind,
            TypeExprKind::Primitive(crustacean_ast::PrimitiveType::Integer)
        ));
    }

    #[test]
    fn parses_lambda_expression_surface() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.lambda_values

function makeAdder
    visibility public
    parameter amount as integer
    returns function taking integer returning integer
begin
    return function
        parameter value as integer
        returns integer
    begin
        value + amount
    end
end
"#,
        );

        let result = parse_source(&source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);

        let Decl::Function(function) = &result.program.declarations[0] else {
            panic!("expected function declaration");
        };
        let [Stmt::Return { value: Some(expr), .. }] = &function.body.statements[..] else {
            panic!("expected lambda return");
        };
        let ExprKind::Lambda {
            parameters,
            return_type,
            body,
        } = &expr.kind
        else {
            panic!("expected lambda expression");
        };
        assert_eq!(parameters.len(), 1);
        assert!(matches!(
            return_type.kind,
            TypeExprKind::Primitive(crustacean_ast::PrimitiveType::Integer)
        ));
        assert!(matches!(body.kind, ExprKind::Binary { .. }));
    }

    #[test]
    fn parses_literal_and_wildcard_match_patterns() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.match_literals

function classify
    visibility public
    parameter flag as boolean
    returns text
begin
    match flag
        when true then
            return "yes"
        when any then
            return "no"
    end
end
"#,
        );

        let result = parse_source(&source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);

        let Decl::Function(function) = &result.program.declarations[0] else {
            panic!("expected function declaration");
        };
        let [Stmt::Match { arms, .. }] = &function.body.statements[..] else {
            panic!("expected match statement");
        };
        assert!(matches!(
            arms[0].pattern.kind,
            crustacean_ast::MatchPatternKind::Boolean(true)
        ));
        assert!(matches!(
            arms[1].pattern.kind,
            crustacean_ast::MatchPatternKind::Wildcard
        ));
    }

    #[test]
    fn parses_pair_types_and_literals() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.pairs

function buildPair
    visibility public
    returns pair of integer and text
begin
    return pair
    begin
        first 1
        second "ada"
    end
end
"#,
        );

        let result = parse_source(&source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);

        let Decl::Function(function) = &result.program.declarations[0] else {
            panic!("expected function declaration");
        };
        assert!(matches!(function.return_type.kind, TypeExprKind::Pair(_, _)));
        let [Stmt::Return { value: Some(expr), .. }] = &function.body.statements[..] else {
            panic!("expected pair return");
        };
        assert!(matches!(expr.kind, ExprKind::Pair { .. }));
    }

    #[test]
    fn parses_with_call_syntax_for_multiple_arguments() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.calls

function add
    visibility public
    parameter left as integer
    parameter right as integer
    returns integer
begin
    return left + right
end

function compute
    visibility private
    returns integer
begin
    return call add with 1, 2
end
"#,
        );

        let result = parse_source(&source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);

        let Decl::Function(function) = &result.program.declarations[1] else {
            panic!("expected compute function");
        };
        let [Stmt::Return { value: Some(expr), .. }] = &function.body.statements[..] else {
            panic!("expected return statement");
        };
        assert!(matches!(
            expr.kind,
            ExprKind::Call {
                ref arguments,
                asynchronously: false,
                ..
            } if arguments.len() == 2
        ));
    }

    #[test]
    fn warns_for_legacy_start_and_bare_call_syntax() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.calls

function fetchScore
    visibility private
    runs asynchronously
    parameter name as text
    returns integer
begin
    return 10
end

function oldStyle
    visibility private
    parameter name as text
    returns integer
begin
    let pendingScore as task of integer = start fetchScore with name
    return add with 1, 2
end
"#,
        );

        let result = parse_source(&source);
        assert!(
            result
                .diagnostics
                .iter()
                .any(|diag| diag.message.contains("deprecated async invocation syntax")),
            "{:?}",
            result.diagnostics
        );
        assert!(
            result
                .diagnostics
                .iter()
                .any(|diag| diag.message.contains("deprecated bare call syntax")),
            "{:?}",
            result.diagnostics
        );
    }

    #[test]
    fn parses_external_binding_function_clause() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.external_lodash

function chunkText
    visibility public
    external binding lodash.chunk
    parameter items as list of text
    parameter size as integer
    returns list of list of text
end
"#,
        );

        let result = parse_source(&source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        let Decl::Function(function) = &result.program.declarations[0] else {
            panic!("expected function declaration");
        };
        let binding = function
            .external_binding
            .as_ref()
            .expect("expected external binding");
        assert_eq!(binding.path.0, vec!["lodash".to_string(), "chunk".to_string()]);
        assert!(function.body.statements.is_empty());
    }
}
