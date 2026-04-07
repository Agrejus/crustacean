use std::collections::{HashMap, HashSet};

use crustacean_ast as ast;
use crustacean_diag::Diagnostic;
use crustacean_hir as hir;
use crustacean_types::Type;

#[derive(Debug, Clone)]
pub struct LowerResult {
    pub module: hir::Module,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn lower_program(program: &ast::Program) -> LowerResult {
    let mut context = LoweringContext::new(program);
    let module = context.lower_program(program);
    LowerResult {
        module,
        diagnostics: context.diagnostics,
    }
}

#[derive(Debug, Clone)]
struct FunctionSignature {
    parameters: Vec<Type>,
    return_type: Type,
}

#[derive(Debug, Clone)]
struct EnumVariantInfo {
    enum_name: String,
}

struct LoweringContext {
    diagnostics: Vec<Diagnostic>,
    records: HashMap<String, hir::RecordDecl>,
    record_names: HashSet<String>,
    enums: HashMap<String, hir::EnumDecl>,
    enum_names: HashSet<String>,
    enum_variants: HashMap<String, Vec<EnumVariantInfo>>,
    alias_defs: HashMap<String, ast::TypeExpr>,
    resolved_aliases: HashMap<String, Type>,
    functions: HashMap<String, FunctionSignature>,
}

impl LoweringContext {
    fn new(program: &ast::Program) -> Self {
        let mut context = Self {
            diagnostics: Vec::new(),
            records: HashMap::new(),
            record_names: HashSet::new(),
            enums: HashMap::new(),
            enum_names: HashSet::new(),
            enum_variants: HashMap::new(),
            alias_defs: HashMap::new(),
            resolved_aliases: HashMap::new(),
            functions: HashMap::new(),
        };

        let mut names = HashMap::<String, usize>::new();
        for declaration in &program.declarations {
            match declaration {
                ast::Decl::Record(record) => {
                    if let Some(previous) = names.insert(record.name.clone(), record.line) {
                        context.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "duplicate top-level declaration `{}` (first declared on line {})",
                                record.name, previous
                            ),
                            record.span,
                        ));
                    }
                    context.record_names.insert(record.name.clone());
                    let mut field_names = HashMap::<String, usize>::new();
                    for field in &record.fields {
                        if let Some(previous) = field_names.insert(field.name.clone(), field.line) {
                            context.diagnostics.push(Diagnostic::at_span(
                                format!(
                                    "duplicate field `{}` in record `{}` (first declared on line {})",
                                    field.name, record.name, previous
                                ),
                                field.span,
                            ));
                        }
                    }
                }
                ast::Decl::Function(function) => {
                    if let Some(previous) = names.insert(function.name.clone(), function.line) {
                        context.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "duplicate top-level declaration `{}` (first declared on line {})",
                                function.name, previous
                            ),
                            function.span,
                        ));
                    }
                    let mut parameter_names = HashMap::<String, usize>::new();
                    for parameter in &function.parameters {
                        if let Some(previous) =
                            parameter_names.insert(parameter.name.clone(), parameter.line)
                        {
                            context.diagnostics.push(Diagnostic::at_span(
                                format!(
                                    "duplicate parameter `{}` in function `{}` (first declared on line {})",
                                    parameter.name, function.name, previous
                                ),
                                parameter.span,
                            ));
                        }
                    }
                }
                ast::Decl::Enum(enm) => {
                    if let Some(previous) = names.insert(enm.name.clone(), enm.line) {
                        context.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "duplicate top-level declaration `{}` (first declared on line {})",
                                enm.name, previous
                            ),
                            enm.span,
                        ));
                    }
                    context.enum_names.insert(enm.name.clone());
                    let mut variant_names = HashMap::<String, usize>::new();
                    for variant in &enm.variants {
                        context
                            .enum_variants
                            .entry(variant.name.clone())
                            .or_default()
                            .push(EnumVariantInfo {
                                enum_name: enm.name.clone(),
                            });
                        if let Some(previous) =
                            variant_names.insert(variant.name.clone(), variant.line)
                        {
                            context.diagnostics.push(Diagnostic::at_span(
                                format!(
                                    "duplicate enum variant `{}` in enum `{}` (first declared on line {})",
                                    variant.name, enm.name, previous
                                ),
                                variant.span,
                            ));
                        }
                    }
                }
                ast::Decl::Alias(alias) => {
                    if let Some(previous) = names.insert(alias.name.clone(), alias.line) {
                        context.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "duplicate top-level declaration `{}` (first declared on line {})",
                                alias.name, previous
                            ),
                            alias.span,
                        ));
                    }
                    context.alias_defs.insert(alias.name.clone(), alias.target.clone());
                }
            }
        }

        for declaration in &program.declarations {
            match declaration {
                ast::Decl::Record(record) => {
                    let lowered = hir::RecordDecl {
                        line: record.line,
                        name: record.name.clone(),
                        exported: record.exported,
                        type_params: record.type_params.clone(),
                        fields: record
                            .fields
                            .iter()
                            .map(|field| hir::FieldDecl {
                                line: field.line,
                                name: field.name.clone(),
                                ty: context.lower_type_expr(&field.ty),
                            })
                            .collect(),
                    };
                    context.records.insert(record.name.clone(), lowered);
                }
                ast::Decl::Function(function) => {
                    let parameters = function
                        .parameters
                        .iter()
                        .map(|param| context.lower_type_expr(&param.ty))
                        .collect();
                    let return_type = context.lower_type_expr(&function.return_type);
                    context.functions.insert(
                        function.name.clone(),
                        FunctionSignature { parameters, return_type },
                    );
                }
                ast::Decl::Enum(enm) => {
                    let variants = enm
                        .variants
                        .iter()
                        .map(|variant| hir::EnumVariantDecl {
                            line: variant.line,
                            name: variant.name.clone(),
                            payload_type: variant
                                .payload_type
                                .as_ref()
                                .map(|ty| context.lower_type_expr(ty)),
                        })
                        .collect();
                    context.enums.insert(
                        enm.name.clone(),
                        hir::EnumDecl {
                            line: enm.line,
                            name: enm.name.clone(),
                            exported: enm.exported,
                            type_params: enm.type_params.clone(),
                            variants,
                        },
                    );
                }
                ast::Decl::Alias(alias) => {
                    let resolved = context.lower_type_expr(&alias.target);
                    context.resolved_aliases.insert(alias.name.clone(), resolved);
                }
            }
        }

        context
    }

    fn lower_program(&mut self, program: &ast::Program) -> hir::Module {
        let mut module = hir::Module {
            name: program.module.as_ref().map(join_qualified_name),
            uses: program
                .uses
                .iter()
                .map(|use_decl| hir::UseDecl {
                    line: use_decl.line,
                    path: join_qualified_name(&use_decl.path),
                    alias: use_decl.alias.clone(),
                    exposing: use_decl.exposing.clone(),
                })
                .collect(),
            aliases: Vec::new(),
            records: Vec::new(),
            enums: Vec::new(),
            functions: Vec::new(),
        };

        for declaration in &program.declarations {
            match declaration {
                ast::Decl::Record(record) => {
                    if let Some(lowered) = self.records.get(&record.name).cloned() {
                        module.records.push(lowered);
                    }
                }
                ast::Decl::Enum(enm) => {
                    if let Some(lowered) = self.enums.get(&enm.name).cloned() {
                        module.enums.push(lowered);
                    }
                }
                ast::Decl::Function(function) => {
                    module.functions.push(self.lower_function(function));
                }
                ast::Decl::Alias(alias) => {
                    module.aliases.push(hir::TypeAliasDecl {
                        line: alias.line,
                        name: alias.name.clone(),
                        exported: alias.exported,
                        type_params: alias.type_params.clone(),
                        target: self.lower_type_expr(&alias.target),
                    });
                }
            }
        }

        module
    }

    fn lower_function(&mut self, function: &ast::FunctionDecl) -> hir::FunctionDecl {
        let return_type = self.lower_type_expr(&function.return_type);
        let parameters: Vec<hir::ParamDecl> = function
            .parameters
            .iter()
            .map(|param| hir::ParamDecl {
                line: param.line,
                name: param.name.clone(),
                ty: self.lower_type_expr(&param.ty),
            })
            .collect();

        let mut scope = Scope::default();
        for param in &parameters {
            scope.locals.insert(
                param.name.clone(),
                LocalInfo {
                    ty: param.ty.clone(),
                    mutable: false,
                },
            );
        }

        let body = self.lower_block(&function.body, &mut scope, &return_type);

        if return_type != Type::Nothing && !block_guarantees_return(&body) {
            self.diagnostics.push(Diagnostic::at_span(
                format!(
                    "not all code paths return a value in function `{}`",
                    function.name
                ),
                function.span,
            ));
        }

        hir::FunctionDecl {
            line: function.line,
            name: function.name.clone(),
            exported: function.exported,
            type_params: function.type_params.clone(),
            parameters,
            return_type,
            body,
        }
    }

    fn lower_block(
        &mut self,
        block: &ast::Block,
        scope: &mut Scope,
        return_type: &Type,
    ) -> hir::Block {
        let statements = block
            .statements
            .iter()
            .map(|stmt| self.lower_stmt(stmt, scope, return_type))
            .collect();
        hir::Block { statements }
    }

    fn lower_stmt(
        &mut self,
        stmt: &ast::Stmt,
        scope: &mut Scope,
        return_type: &Type,
    ) -> hir::Stmt {
        match stmt {
            ast::Stmt::Let {
                line,
                span,
                name,
                mutable,
                ty,
                value,
            } => {
                let (declared, lowered_value) = if let Some(ty) = ty {
                    let declared = self.lower_type_expr(ty);
                    let lowered_value = self.lower_expr(value, scope, Some(&declared));
                    if !declared.is_assignable_from(&lowered_value.ty) {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "cannot assign `{}` to variable `{}` of type `{}`",
                                lowered_value.ty.display_name(),
                                name,
                                declared.display_name()
                            ),
                            *span,
                        ));
                    }
                    (declared, lowered_value)
                } else {
                    let lowered_value = self.lower_expr(value, scope, None);
                    (lowered_value.ty.clone(), lowered_value)
                };
                if scope.locals.contains_key(name) {
                    self.diagnostics.push(Diagnostic::at_span(
                        format!("duplicate local declaration `{name}`"),
                        *span,
                    ));
                }
                scope.locals.insert(
                    name.clone(),
                    LocalInfo {
                        ty: declared.clone(),
                        mutable: *mutable,
                    },
                );
                hir::Stmt::Let {
                    line: *line,
                    name: name.clone(),
                    mutable: *mutable,
                    ty: declared,
                    value: lowered_value,
                }
            }
            ast::Stmt::Set { line, span, name, value } => {
                let local = scope.locals.get(name).cloned();
                let expected_type = local.as_ref().map(|item| &item.ty);
                let lowered_value = self.lower_expr(value, scope, expected_type);

                match local {
                    Some(info) => {
                        if !info.mutable {
                            self.diagnostics.push(Diagnostic::at_span(format!(
                                "cannot assign to immutable variable `{name}`"
                            ), *span));
                        }
                        if !info.ty.is_assignable_from(&lowered_value.ty) {
                            self.diagnostics.push(Diagnostic::at_span(format!(
                                "cannot assign `{}` to `{}` of type `{}`",
                                lowered_value.ty.display_name(),
                                name,
                                info.ty.display_name()
                            ), *span));
                        }
                    }
                    None => self.diagnostics.push(Diagnostic::at_span(format!(
                        "cannot assign to unknown variable `{name}`"
                    ), *span)),
                }

                hir::Stmt::Set {
                    line: *line,
                    name: name.clone(),
                    value: lowered_value,
                }
            }
            ast::Stmt::If {
                line,
                span,
                condition,
                then_block,
                else_block,
            } => {
                let lowered_condition = self.lower_expr(condition, scope, Some(&Type::Boolean));
                if lowered_condition.ty != Type::Boolean {
                    self.diagnostics
                        .push(Diagnostic::at_span("if condition must have type `boolean`", *span));
                }

                let mut then_scope = scope.clone();
                let then_block = self.lower_block(then_block, &mut then_scope, return_type);
                let else_block = else_block.as_ref().map(|block| {
                    let mut else_scope = scope.clone();
                    self.lower_block(block, &mut else_scope, return_type)
                });

                hir::Stmt::If {
                    line: *line,
                    condition: lowered_condition,
                    then_block,
                    else_block,
                }
            }
            ast::Stmt::While {
                line,
                span,
                condition,
                body,
            } => {
                let lowered_condition = self.lower_expr(condition, scope, Some(&Type::Boolean));
                if lowered_condition.ty != Type::Boolean {
                    self.diagnostics
                        .push(Diagnostic::at_span("while condition must have type `boolean`", *span));
                }
                let mut body_scope = scope.clone();
                let body = self.lower_block(body, &mut body_scope, return_type);
                hir::Stmt::While {
                    line: *line,
                    condition: lowered_condition,
                    body,
                }
            }
            ast::Stmt::ForEach {
                line,
                span,
                item_name,
                iterable,
                body,
            } => {
                let iterable_expr = self.lower_expr(iterable, scope, None);
                let item_type = match &iterable_expr.ty {
                    Type::List(item) => item.as_ref().clone(),
                    other => {
                        self.diagnostics.push(Diagnostic::at_span(format!(
                            "for each requires a list, found `{}`",
                            other.display_name()
                        ), *span));
                        Type::Nothing
                    }
                };

                let mut body_scope = scope.clone();
                body_scope.locals.insert(
                    item_name.clone(),
                    LocalInfo {
                        ty: item_type.clone(),
                        mutable: false,
                    },
                );
                let body = self.lower_block(body, &mut body_scope, return_type);

                hir::Stmt::ForEach {
                    line: *line,
                    item_name: item_name.clone(),
                    item_type,
                    iterable: iterable_expr,
                    body,
                }
            }
            ast::Stmt::Return { line, span, value } => {
                let lowered = value
                    .as_ref()
                    .map(|expr| self.lower_expr(expr, scope, Some(return_type)));
                if let Some(expr) = &lowered {
                    if !return_type.is_assignable_from(&expr.ty) {
                        self.diagnostics.push(Diagnostic::at_span(format!(
                            "return type mismatch: expected `{}`, found `{}`",
                            return_type.display_name(),
                            expr.ty.display_name()
                        ), *span));
                    }
                } else if *return_type != Type::Nothing {
                    self.diagnostics
                        .push(Diagnostic::at_span("non-`nothing` function must return a value", *span));
                }
                hir::Stmt::Return {
                    line: *line,
                    value: lowered,
                }
            }
            ast::Stmt::Match {
                line,
                span,
                subject,
                arms,
            } => {
                let lowered_subject = self.lower_expr(subject, scope, None);
                let lowered_arms = arms
                    .iter()
                    .map(|arm| self.lower_match_arm(arm, &lowered_subject.ty, scope, return_type))
                    .collect::<Vec<_>>();
                self.validate_match_exhaustiveness(&lowered_subject.ty, &lowered_arms, *span);
                hir::Stmt::Match {
                    line: *line,
                    subject: lowered_subject,
                    arms: lowered_arms,
                }
            }
            ast::Stmt::Expr { line, span, expr } => {
                let lowered = self.lower_expr(expr, scope, None);
                if !matches!(lowered.kind, hir::ExprKind::Call { .. }) || lowered.ty != Type::Nothing {
                    self.diagnostics.push(Diagnostic::at_span(
                        "expression statements must be calls returning `nothing`",
                        *span,
                    ));
                }
                hir::Stmt::Expr {
                    line: *line,
                    expr: lowered,
                }
            }
        }
    }

    fn lower_match_arm(
        &mut self,
        arm: &ast::MatchArm,
        subject_type: &Type,
        scope: &Scope,
        return_type: &Type,
    ) -> hir::MatchArm {
        let mut arm_scope = scope.clone();
        let pattern = self.lower_match_pattern(&arm.pattern, subject_type, &mut arm_scope);
        let body = self.lower_block(&arm.body, &mut arm_scope, return_type);
        hir::MatchArm {
            line: arm.line,
            pattern,
            body,
        }
    }

    fn lower_match_pattern(
        &mut self,
        pattern: &ast::MatchPattern,
        subject_type: &Type,
        scope: &mut Scope,
    ) -> hir::MatchPattern {
        let kind = match (&pattern.kind, subject_type) {
            (ast::MatchPatternKind::Some(binding), Type::Optional(inner)) => {
                if let Some(binding) = binding {
                    scope.locals.insert(
                        binding.clone(),
                        LocalInfo {
                            ty: inner.as_ref().clone(),
                            mutable: false,
                        },
                    );
                }
                hir::MatchPatternKind::Some(binding.clone())
            }
            (ast::MatchPatternKind::None, Type::Optional(_)) => hir::MatchPatternKind::None,
            (ast::MatchPatternKind::Ok(binding), Type::Result(ok, _)) => {
                if let Some(binding) = binding {
                    scope.locals.insert(
                        binding.clone(),
                        LocalInfo {
                            ty: ok.as_ref().clone(),
                            mutable: false,
                        },
                    );
                }
                hir::MatchPatternKind::Ok(binding.clone())
            }
            (ast::MatchPatternKind::Error(binding), Type::Result(_, error)) => {
                if let Some(binding) = binding {
                    scope.locals.insert(
                        binding.clone(),
                        LocalInfo {
                            ty: error.as_ref().clone(),
                            mutable: false,
                        },
                    );
                }
                hir::MatchPatternKind::Error(binding.clone())
            }
            (ast::MatchPatternKind::Variant { variant_name, binding }, Type::Named(enum_name))
            | (
                ast::MatchPatternKind::Variant { variant_name, binding },
                Type::Applied(enum_name, _),
            ) => {
                let payload_type = self
                    .enums
                    .get(enum_name)
                    .and_then(|enm| enm.variants.iter().find(|variant| variant.name == *variant_name))
                    .and_then(|variant| variant.payload_type.clone());
                if let Some(binding_name) = binding {
                    if let Some(payload_type) = &payload_type {
                        scope.locals.insert(
                            binding_name.clone(),
                            LocalInfo {
                                ty: payload_type.clone(),
                                mutable: false,
                            },
                        );
                    } else {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!("variant `{variant_name}` does not carry a payload"),
                            pattern.span,
                        ));
                    }
                }
                hir::MatchPatternKind::Variant {
                    enum_name: enum_name.clone(),
                    variant_name: variant_name.clone(),
                    binding: binding.clone(),
                    payload_type,
                }
            }
            _ => {
                self.diagnostics.push(Diagnostic::at_span(
                    format!(
                        "pattern `{}` is not valid for subject type `{}`",
                        self.describe_match_pattern(&pattern.kind),
                        subject_type.display_name()
                    ),
                    pattern.span,
                ));
                hir::MatchPatternKind::None
            }
        };

        hir::MatchPattern {
            line: pattern.line,
            kind,
        }
    }

    fn validate_match_exhaustiveness(
        &mut self,
        subject_type: &Type,
        arms: &[hir::MatchArm],
        span: crustacean_source::SourceSpan,
    ) {
        let covered = arms
            .iter()
            .map(|arm| match &arm.pattern.kind {
                hir::MatchPatternKind::Some(_) => String::from("some"),
                hir::MatchPatternKind::None => String::from("none"),
                hir::MatchPatternKind::Ok(_) => String::from("ok"),
                hir::MatchPatternKind::Error(_) => String::from("error"),
                hir::MatchPatternKind::Variant { variant_name, .. } => variant_name.clone(),
            })
            .collect::<HashSet<_>>();

        let required = match subject_type {
            Type::Optional(_) => vec![String::from("some"), String::from("none")],
            Type::Result(_, _) => vec![String::from("ok"), String::from("error")],
            Type::Named(name) | Type::Applied(name, _) => self
                .enums
                .get(name)
                .map(|enm| enm.variants.iter().map(|variant| variant.name.clone()).collect())
                .unwrap_or_default(),
            _ => Vec::new(),
        };

        let missing = required
            .into_iter()
            .filter(|item| !covered.contains(item))
            .collect::<Vec<_>>();

        if !missing.is_empty() {
            self.diagnostics.push(Diagnostic::at_span(
                format!("non-exhaustive match, missing: {}", missing.join(", ")),
                span,
            ));
        }
    }

    fn describe_match_pattern(&self, pattern: &ast::MatchPatternKind) -> String {
        match pattern {
            ast::MatchPatternKind::Some(_) => String::from("some"),
            ast::MatchPatternKind::None => String::from("none"),
            ast::MatchPatternKind::Ok(_) => String::from("ok"),
            ast::MatchPatternKind::Error(_) => String::from("error"),
            ast::MatchPatternKind::Variant { variant_name, .. } => variant_name.clone(),
        }
    }

    fn lower_expr(
        &mut self,
        expr: &ast::Expr,
        scope: &Scope,
        expected: Option<&Type>,
    ) -> hir::Expr {
        match &expr.kind {
            ast::ExprKind::Integer(value) => hir::Expr {
                line: expr.line,
                ty: Type::Integer,
                kind: hir::ExprKind::Integer(*value),
            },
            ast::ExprKind::Decimal(value) => hir::Expr {
                line: expr.line,
                ty: Type::Decimal,
                kind: hir::ExprKind::Decimal(value.clone()),
            },
            ast::ExprKind::Boolean(value) => hir::Expr {
                line: expr.line,
                ty: Type::Boolean,
                kind: hir::ExprKind::Boolean(*value),
            },
            ast::ExprKind::Text(value) => hir::Expr {
                line: expr.line,
                ty: Type::Text,
                kind: hir::ExprKind::Text(value.clone()),
            },
            ast::ExprKind::Name(name) => {
                if let Some(local) = scope.locals.get(name) {
                    return hir::Expr {
                        line: expr.line,
                        ty: local.ty.clone(),
                        kind: hir::ExprKind::Name(name.clone()),
                    };
                }

                if let Some(variants) = self.enum_variants.get(name) {
                    if variants.len() == 1 {
                        let info = &variants[0];
                        return hir::Expr {
                            line: expr.line,
                            ty: Type::Named(info.enum_name.clone()),
                            kind: hir::ExprKind::EnumValue {
                                enum_name: info.enum_name.clone(),
                                type_arguments: Vec::new(),
                                variant_name: name.clone(),
                                is_tagged: self
                                    .enums
                                    .get(&info.enum_name)
                                    .is_some_and(|enm| enm.variants.iter().any(|variant| variant.payload_type.is_some())),
                                payload: None,
                            },
                        };
                    }

                    let mut candidates = variants
                        .iter()
                        .map(|item| item.enum_name.clone())
                        .collect::<Vec<_>>();
                    candidates.sort();
                    self.diagnostics.push(Diagnostic::at_span(
                        format!(
                            "ambiguous enum variant `{}`; could belong to {}",
                            name,
                            candidates.join(", ")
                        ),
                        expr.span,
                    ));
                    return hir::Expr {
                        line: expr.line,
                        ty: Type::Nothing,
                        kind: hir::ExprKind::Name(name.clone()),
                    };
                }

                if self.functions.contains_key(name) {
                    return hir::Expr {
                        line: expr.line,
                        ty: Type::Nothing,
                        kind: hir::ExprKind::Name(name.clone()),
                    };
                }

                self.diagnostics.push(Diagnostic::at_span(
                    format!("unknown identifier `{name}`"),
                    expr.span,
                ));
                hir::Expr {
                    line: expr.line,
                    ty: Type::Nothing,
                    kind: hir::ExprKind::Name(name.clone()),
                }
            }
            ast::ExprKind::List(items) => {
                let expected_item = match expected {
                    Some(Type::List(item)) => Some(item.as_ref()),
                    _ => None,
                };
                let lowered_items: Vec<_> = items
                    .iter()
                    .map(|item| self.lower_expr(item, scope, expected_item))
                    .collect();

                let item_type = expected_item
                    .cloned()
                    .unwrap_or_else(|| lowered_items.first().map(|item| item.ty.clone()).unwrap_or(Type::Nothing));

                if items.is_empty() && expected_item.is_none() {
                    self.diagnostics.push(Diagnostic::at_span(
                        "empty list literal requires contextual typing",
                        expr.span,
                    ));
                }

                for (item, lowered_item) in items.iter().zip(&lowered_items) {
                    if !item_type.is_assignable_from(&lowered_item.ty) {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "list literal item type mismatch: expected `{}`, found `{}`",
                                item_type.display_name(),
                                lowered_item.ty.display_name()
                            ),
                            item.span,
                        ));
                    }
                }

                hir::Expr {
                    line: expr.line,
                    ty: Type::List(Box::new(item_type)),
                    kind: hir::ExprKind::List(lowered_items),
                }
            }
            ast::ExprKind::Map(entries) => {
                let (expected_key, expected_value) = match expected {
                    Some(Type::Map(key, value)) => (Some(key.as_ref()), Some(value.as_ref())),
                    _ => (None, None),
                };

                let lowered_entries: Vec<_> = entries
                    .iter()
                    .map(|entry| hir::MapEntryExpr {
                        line: entry.line,
                        key: self.lower_expr(&entry.key, scope, expected_key),
                        value: self.lower_expr(&entry.value, scope, expected_value),
                    })
                    .collect();

                let key_type = expected_key
                    .cloned()
                    .unwrap_or_else(|| lowered_entries.first().map(|entry| entry.key.ty.clone()).unwrap_or(Type::Nothing));
                let value_type = expected_value
                    .cloned()
                    .unwrap_or_else(|| lowered_entries.first().map(|entry| entry.value.ty.clone()).unwrap_or(Type::Nothing));

                if entries.is_empty() && (expected_key.is_none() || expected_value.is_none()) {
                    self.diagnostics.push(Diagnostic::at_span(
                        "empty map literal requires contextual typing",
                        expr.span,
                    ));
                }

                for (entry, lowered_entry) in entries.iter().zip(&lowered_entries) {
                    if !key_type.is_assignable_from(&lowered_entry.key.ty) {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "map literal key type mismatch: expected `{}`, found `{}`",
                                key_type.display_name(),
                                lowered_entry.key.ty.display_name()
                            ),
                            entry.key.span,
                        ));
                    }
                    if !value_type.is_assignable_from(&lowered_entry.value.ty) {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "map literal value type mismatch: expected `{}`, found `{}`",
                                value_type.display_name(),
                                lowered_entry.value.ty.display_name()
                            ),
                            entry.value.span,
                        ));
                    }
                }

                hir::Expr {
                    line: expr.line,
                    ty: Type::Map(Box::new(key_type), Box::new(value_type)),
                    kind: hir::ExprKind::Map(lowered_entries),
                }
            }
            ast::ExprKind::Call { callee, arguments } => {
                if let ast::ExprKind::Name(name) = &callee.kind {
                    if let Some(kind) = builtin_kind(name) {
                        return self.lower_builtin_call(kind, name, expr, arguments, scope);
                    }
                }

                let signature = match &callee.kind {
                    ast::ExprKind::Name(name) => self.functions.get(name).cloned(),
                    _ => None,
                };
                let lowered_callee = self.lower_expr(callee, scope, None);
                let lowered_arguments: Vec<_> = arguments
                    .iter()
                    .enumerate()
                    .map(|(index, argument)| {
                        let expected_argument = signature
                            .as_ref()
                            .and_then(|item| item.parameters.get(index));
                        self.lower_expr(argument, scope, expected_argument)
                    })
                    .collect();

                if let Some(signature) = &signature {
                    if signature.parameters.len() != arguments.len() {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "function call expected {} argument(s), found {}",
                                signature.parameters.len(),
                                arguments.len()
                            ),
                            expr.span,
                        ));
                    }
                }

                hir::Expr {
                    line: expr.line,
                    ty: signature
                        .as_ref()
                        .map(|item| {
                            let bindings = infer_type_bindings(&item.parameters, &lowered_arguments);
                            substitute_type(&item.return_type, &bindings)
                        })
                        .unwrap_or(Type::Nothing),
                    kind: hir::ExprKind::Call {
                        callee: Box::new(lowered_callee),
                        arguments: lowered_arguments,
                    },
                }
            }
            ast::ExprKind::Member { base, member } => {
                if let ast::ExprKind::Name(name) = &base.kind {
                    if let Some(enm) = self.enums.get(name) {
                        if enm.variants.iter().any(|variant| variant.name == *member) {
                            return hir::Expr {
                                line: expr.line,
                                ty: Type::Named(name.clone()),
                                kind: hir::ExprKind::EnumValue {
                                    enum_name: name.clone(),
                                    type_arguments: Vec::new(),
                                    variant_name: member.clone(),
                                    is_tagged: enm.variants.iter().any(|variant| variant.payload_type.is_some()),
                                    payload: None,
                                },
                            };
                        }
                    }
                }
                let lowered_base = self.lower_expr(base, scope, None);
                let ty = self.lookup_member_type(&lowered_base.ty, member, expr.span);
                hir::Expr {
                    line: expr.line,
                    ty,
                    kind: hir::ExprKind::Member {
                        base: Box::new(lowered_base),
                        member: member.clone(),
                    },
                }
            }
            ast::ExprKind::EnumValue {
                enum_name,
                type_arguments,
                variant_name,
                payload,
            } => {
                let lowered_payload = payload
                    .as_ref()
                    .map(|payload| Box::new(self.lower_expr(payload, scope, None)));
                let lowered_type_arguments = type_arguments
                    .iter()
                    .map(|argument| self.lower_type_expr(argument))
                    .collect::<Vec<_>>();
                hir::Expr {
                    line: expr.line,
                    ty: if lowered_type_arguments.is_empty() {
                        Type::Named(enum_name.clone())
                    } else {
                        Type::Applied(enum_name.clone(), lowered_type_arguments.clone())
                    },
                    kind: hir::ExprKind::EnumValue {
                        enum_name: enum_name.clone(),
                        type_arguments: lowered_type_arguments,
                        variant_name: variant_name.clone(),
                        is_tagged: self
                            .enums
                            .get(enum_name)
                            .is_some_and(|enm| enm.variants.iter().any(|variant| variant.payload_type.is_some())),
                        payload: lowered_payload,
                    },
                }
            }
            ast::ExprKind::Index { base, index } => {
                let lowered_base = self.lower_expr(base, scope, None);
                let expected_index = match &lowered_base.ty {
                    Type::List(_) => Some(&Type::Integer),
                    Type::Map(key, _) => Some(key.as_ref()),
                    _ => None,
                };
                let lowered_index = self.lower_expr(index, scope, expected_index);

                let result_type = match &lowered_base.ty {
                    Type::List(item) => {
                        if lowered_index.ty != Type::Integer {
                            self.diagnostics.push(Diagnostic::at_span(
                                format!(
                                    "list index must be `integer`, found `{}`",
                                    lowered_index.ty.display_name()
                                ),
                                index.span,
                            ));
                        }
                        item.as_ref().clone()
                    }
                    Type::Map(key, value) => {
                        if !key.is_assignable_from(&lowered_index.ty) {
                            self.diagnostics.push(Diagnostic::at_span(
                                format!(
                                    "map index must be `{}`, found `{}`",
                                    key.display_name(),
                                    lowered_index.ty.display_name()
                                ),
                                index.span,
                            ));
                        }
                        value.as_ref().clone()
                    }
                    other => {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "indexing is only supported on lists and maps, found `{}`",
                                other.display_name()
                            ),
                            expr.span,
                        ));
                        Type::Nothing
                    }
                };

                hir::Expr {
                    line: expr.line,
                    ty: result_type,
                    kind: hir::ExprKind::Index {
                        base: Box::new(lowered_base),
                        index: Box::new(lowered_index),
                    },
                }
            }
            ast::ExprKind::Unary { op, expr: inner } => {
                let lowered_expr = self.lower_expr(inner, scope, None);
                let ty = match op {
                    ast::UnaryOp::Not => Type::Boolean,
                    ast::UnaryOp::Negate => lowered_expr.ty.clone(),
                };
                hir::Expr {
                    line: expr.line,
                    ty,
                    kind: hir::ExprKind::Unary {
                        op: map_unary_op(op),
                        expr: Box::new(lowered_expr),
                    },
                }
            }
            ast::ExprKind::Binary { op, left, right } => {
                let lowered_left = self.lower_expr(left, scope, None);
                let lowered_right = self.lower_expr(right, scope, Some(&lowered_left.ty));
                let ty = infer_binary_type(op, &lowered_left.ty, &lowered_right.ty);
                hir::Expr {
                    line: expr.line,
                    ty,
                    kind: hir::ExprKind::Binary {
                        op: map_binary_op(op),
                        left: Box::new(lowered_left),
                        right: Box::new(lowered_right),
                    },
                }
            }
            ast::ExprKind::RecordLiteral {
                type_name,
                type_arguments,
                fields,
            } => {
                let record = self.records.get(type_name).cloned();
                let lowered_type_arguments = type_arguments
                    .iter()
                    .map(|argument| self.lower_type_expr(argument))
                    .collect::<Vec<_>>();
                if let Some(record) = &record {
                    let mut seen = HashMap::<String, usize>::new();
                    for field in fields {
                        if let Some(first_line) = seen.insert(field.name.clone(), field.line) {
                            self.diagnostics.push(Diagnostic::at_span(
                                format!(
                                    "duplicate record field `{}` in literal (first seen on line {})",
                                    field.name, first_line
                                ),
                                field.span,
                            ));
                        }
                    }

                    for required in &record.fields {
                        if !fields.iter().any(|field| field.name == required.name) {
                            self.diagnostics.push(Diagnostic::at_span(
                                format!(
                                    "record literal for `{}` is missing field `{}`",
                                    type_name, required.name
                                ),
                                expr.span,
                            ));
                        }
                    }
                }

                let hir_fields = fields
                    .iter()
                    .map(|field| {
                        let expected_field = record
                            .as_ref()
                            .and_then(|item| item.fields.iter().find(|candidate| candidate.name == field.name))
                            .map(|item| &item.ty);
                        if record.is_some() && expected_field.is_none() {
                            self.diagnostics.push(Diagnostic::at_span(
                                format!("unknown field `{}` for record `{}`", field.name, type_name),
                                field.span,
                            ));
                        }
                        let value = self.lower_expr(&field.value, scope, expected_field);
                        hir::RecordFieldValue {
                            line: field.line,
                            name: field.name.clone(),
                            value,
                        }
                    })
                    .collect();

                if record.is_none() {
                    self.diagnostics.push(Diagnostic::at_span(
                        format!("unknown record type `{type_name}`"),
                        expr.span,
                    ));
                }

                hir::Expr {
                    line: expr.line,
                    ty: if lowered_type_arguments.is_empty() {
                        Type::Named(type_name.clone())
                    } else {
                        Type::Applied(type_name.clone(), lowered_type_arguments.clone())
                    },
                    kind: hir::ExprKind::RecordLiteral {
                        type_name: type_name.clone(),
                        type_arguments: lowered_type_arguments,
                        fields: hir_fields,
                    },
                }
            }
            ast::ExprKind::Some(value) => {
                let lowered_value = self.lower_expr(value, scope, expected_optional_inner(expected));
                hir::Expr {
                    line: expr.line,
                    ty: Type::Optional(Box::new(lowered_value.ty.clone())),
                    kind: hir::ExprKind::Some(Box::new(lowered_value)),
                }
            }
            ast::ExprKind::None => hir::Expr {
                line: expr.line,
                ty: expected
                    .cloned()
                    .unwrap_or(Type::Optional(Box::new(Type::Nothing))),
                kind: hir::ExprKind::None,
            },
            ast::ExprKind::Ok(value) => {
                let lowered_value = self.lower_expr(value, scope, expected_result_ok(expected));
                let ty = match expected {
                    Some(Type::Result(_, error)) => {
                        Type::Result(Box::new(lowered_value.ty.clone()), error.clone())
                    }
                    _ => Type::Result(Box::new(lowered_value.ty.clone()), Box::new(Type::Nothing)),
                };
                hir::Expr {
                    line: expr.line,
                    ty,
                    kind: hir::ExprKind::Ok(Box::new(lowered_value)),
                }
            }
            ast::ExprKind::Error(value) => {
                let lowered_value = self.lower_expr(value, scope, expected_result_error(expected));
                let ty = match expected {
                    Some(Type::Result(ok, _)) => {
                        Type::Result(ok.clone(), Box::new(lowered_value.ty.clone()))
                    }
                    _ => Type::Result(Box::new(Type::Nothing), Box::new(lowered_value.ty.clone())),
                };
                hir::Expr {
                    line: expr.line,
                    ty,
                    kind: hir::ExprKind::Error(Box::new(lowered_value)),
                }
            }
        }
    }

    fn lower_builtin_call(
        &mut self,
        kind: hir::BuiltinCallKind,
        name: &str,
        expr: &ast::Expr,
        arguments: &[ast::Expr],
        scope: &Scope,
    ) -> hir::Expr {
        let lowered_arguments: Vec<_> = arguments
            .iter()
            .map(|argument| self.lower_expr(argument, scope, None))
            .collect();

        let ty = match kind {
            hir::BuiltinCallKind::Length => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 1);
                match lowered_arguments.first().map(|arg| &arg.ty) {
                    Some(Type::Text) | Some(Type::List(_)) => Type::Integer,
                    Some(other) => {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "`length` requires `text` or `list`, found `{}`",
                                other.display_name()
                            ),
                            expr.span,
                        ));
                        Type::Integer
                    }
                    None => Type::Integer,
                }
            }
            hir::BuiltinCallKind::Contains => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 2);
                match lowered_arguments.first().map(|arg| &arg.ty) {
                    Some(Type::Text) => {
                        if let Some(value) = lowered_arguments.get(1) {
                            if value.ty != Type::Text {
                                self.diagnostics.push(Diagnostic::at_span(
                                    format!(
                                        "`contains(text, value)` requires `text` value, found `{}`",
                                        value.ty.display_name()
                                    ),
                                    arguments[1].span,
                                ));
                            }
                        }
                        Type::Boolean
                    }
                    Some(Type::List(item)) => {
                        if let Some(value) = lowered_arguments.get(1) {
                            if !item.is_assignable_from(&value.ty) {
                                self.diagnostics.push(Diagnostic::at_span(
                                    format!(
                                        "`contains(list, value)` requires `{}`, found `{}`",
                                        item.display_name(),
                                        value.ty.display_name()
                                    ),
                                    arguments[1].span,
                                ));
                            }
                        }
                        Type::Boolean
                    }
                    Some(Type::Map(key, _)) => {
                        if let Some(value) = lowered_arguments.get(1) {
                            if !key.is_assignable_from(&value.ty) {
                                self.diagnostics.push(Diagnostic::at_span(
                                    format!(
                                        "`contains(map, key)` requires `{}`, found `{}`",
                                        key.display_name(),
                                        value.ty.display_name()
                                    ),
                                    arguments[1].span,
                                ));
                            }
                        }
                        Type::Boolean
                    }
                    Some(other) => {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "`contains` requires `text`, `list`, or `map`, found `{}`",
                                other.display_name()
                            ),
                            expr.span,
                        ));
                        Type::Boolean
                    }
                    None => Type::Boolean,
                }
            }
            hir::BuiltinCallKind::Append => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 2);
                match lowered_arguments.first().map(|arg| &arg.ty) {
                    Some(Type::List(item)) => {
                        if let Some(value) = lowered_arguments.get(1) {
                            if !item.is_assignable_from(&value.ty) {
                                self.diagnostics.push(Diagnostic::at_span(
                                    format!(
                                        "`append(list, item)` requires `{}`, found `{}`",
                                        item.display_name(),
                                        value.ty.display_name()
                                    ),
                                    arguments[1].span,
                                ));
                            }
                        }
                        Type::List(item.clone())
                    }
                    Some(other) => {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!("`append` requires `list`, found `{}`", other.display_name()),
                            expr.span,
                        ));
                        Type::Nothing
                    }
                    None => Type::Nothing,
                }
            }
            hir::BuiltinCallKind::ToText => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 1);
                if let Some(argument) = lowered_arguments.first() {
                    if !argument.ty.is_primitive() {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "`toText` requires a primitive value, found `{}`",
                                argument.ty.display_name()
                            ),
                            arguments[0].span,
                        ));
                    }
                }
                Type::Text
            }
            hir::BuiltinCallKind::Get => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 2);
                match lowered_arguments.first().map(|arg| &arg.ty) {
                    Some(Type::List(item)) => {
                        if let Some(index) = lowered_arguments.get(1) {
                            if index.ty != Type::Integer {
                                self.diagnostics.push(Diagnostic::at_span(
                                    format!(
                                        "`get(list, index)` requires `integer` index, found `{}`",
                                        index.ty.display_name()
                                    ),
                                    arguments[1].span,
                                ));
                            }
                        }
                        Type::Optional(item.clone())
                    }
                    Some(Type::Map(key, value)) => {
                        if let Some(index) = lowered_arguments.get(1) {
                            if !key.is_assignable_from(&index.ty) {
                                self.diagnostics.push(Diagnostic::at_span(
                                    format!(
                                        "`get(map, key)` requires `{}`, found `{}`",
                                        key.display_name(),
                                        index.ty.display_name()
                                    ),
                                    arguments[1].span,
                                ));
                            }
                        }
                        Type::Optional(value.clone())
                    }
                    Some(other) => {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!("`get` requires `list` or `map`, found `{}`", other.display_name()),
                            expr.span,
                        ));
                        Type::Optional(Box::new(Type::Nothing))
                    }
                    None => Type::Optional(Box::new(Type::Nothing)),
                }
            }
            hir::BuiltinCallKind::IsSome | hir::BuiltinCallKind::IsNone => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 1);
                if let Some(argument) = lowered_arguments.first() {
                    if !matches!(argument.ty, Type::Optional(_)) {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "`{name}` requires `optional`, found `{}`",
                                argument.ty.display_name()
                            ),
                            arguments[0].span,
                        ));
                    }
                }
                Type::Boolean
            }
            hir::BuiltinCallKind::ValueOr => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 2);
                match lowered_arguments.first().map(|arg| &arg.ty) {
                    Some(Type::Optional(inner)) => {
                        if let Some(fallback) = lowered_arguments.get(1) {
                            if !inner.is_assignable_from(&fallback.ty) {
                                self.diagnostics.push(Diagnostic::at_span(
                                    format!(
                                        "`valueOr(optional, fallback)` requires fallback `{}`, found `{}`",
                                        inner.display_name(),
                                        fallback.ty.display_name()
                                    ),
                                    arguments[1].span,
                                ));
                            }
                        }
                        inner.as_ref().clone()
                    }
                    Some(other) => {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "`valueOr` requires `optional`, found `{}`",
                                other.display_name()
                            ),
                            expr.span,
                        ));
                        Type::Nothing
                    }
                    None => Type::Nothing,
                }
            }
            hir::BuiltinCallKind::IsOk | hir::BuiltinCallKind::IsError => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 1);
                if let Some(argument) = lowered_arguments.first() {
                    if !matches!(argument.ty, Type::Result(_, _)) {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "`{name}` requires `result`, found `{}`",
                                argument.ty.display_name()
                            ),
                            arguments[0].span,
                        ));
                    }
                }
                Type::Boolean
            }
        };

        hir::Expr {
            line: expr.line,
            ty,
            kind: hir::ExprKind::BuiltinCall {
                kind,
                arguments: lowered_arguments,
            },
        }
    }

    fn lookup_member_type(&mut self, base_type: &Type, member: &str, span: crustacean_source::SourceSpan) -> Type {
        match base_type {
            Type::Named(name) => self
                .records
                .get(&self.resolve_type_name(name))
                .and_then(|record| record.fields.iter().find(|field| field.name == member))
                .map(|field| field.ty.clone())
                .unwrap_or_else(|| {
                    self.diagnostics.push(Diagnostic::at_span(format!(
                        "type `{}` has no field `{member}`",
                        name
                    ), span));
                    Type::Nothing
                }),
            Type::Applied(name, arguments) => self
                .records
                .get(&self.resolve_type_name(name))
                .and_then(|record| {
                    let bindings = record
                        .type_params
                        .iter()
                        .cloned()
                        .zip(arguments.iter().cloned())
                        .collect::<HashMap<_, _>>();
                    record
                        .fields
                        .iter()
                        .find(|field| field.name == member)
                        .map(|field| substitute_type(&field.ty, &bindings))
                })
                .unwrap_or_else(|| {
                    self.diagnostics.push(Diagnostic::at_span(format!(
                        "type `{}` has no field `{member}`",
                        name
                    ), span));
                    Type::Nothing
                }),
            _ => {
                self.diagnostics.push(Diagnostic::at_span(format!(
                    "cannot access field `{member}` on `{}`",
                    base_type.display_name()
                ), span));
                Type::Nothing
            }
        }
    }

    fn lower_type_expr(&mut self, ty: &ast::TypeExpr) -> Type {
        self.lower_type_expr_with_stack(ty, &mut Vec::new())
    }

    fn lower_type_expr_with_stack(&mut self, ty: &ast::TypeExpr, stack: &mut Vec<String>) -> Type {
        match &ty.kind {
            ast::TypeExprKind::Primitive(primitive) => match primitive {
                ast::PrimitiveType::Integer => Type::Integer,
                ast::PrimitiveType::Decimal => Type::Decimal,
                ast::PrimitiveType::Boolean => Type::Boolean,
                ast::PrimitiveType::Text => Type::Text,
                ast::PrimitiveType::Nothing => Type::Nothing,
            },
            ast::TypeExprKind::Named { name, arguments } => {
                let joined = join_qualified_name(name);
                if joined.split('.').count() == 1
                    && self.alias_defs.get(&joined).is_none()
                    && !self.record_names.contains(&joined)
                    && !self.enum_names.contains(&joined)
                    && joined
                        .chars()
                        .next()
                        .map(|ch| ch.is_ascii_uppercase())
                        .unwrap_or(false)
                {
                    return Type::TypeParam(joined);
                }

                if arguments.is_empty() {
                    self.resolve_named_type(&joined, ty.span, stack)
                } else {
                    let lowered_arguments = arguments
                        .iter()
                        .map(|argument| self.lower_type_expr_with_stack(argument, stack))
                        .collect::<Vec<_>>();
                    Type::Applied(joined, lowered_arguments)
                }
            }
            ast::TypeExprKind::List(item) => {
                Type::List(Box::new(self.lower_type_expr_with_stack(item, stack)))
            }
            ast::TypeExprKind::Map(key, value) => Type::Map(
                Box::new(self.lower_type_expr_with_stack(key, stack)),
                Box::new(self.lower_type_expr_with_stack(value, stack)),
            ),
            ast::TypeExprKind::Optional(inner) => {
                Type::Optional(Box::new(self.lower_type_expr_with_stack(inner, stack)))
            }
            ast::TypeExprKind::Result(ok, error) => Type::Result(
                Box::new(self.lower_type_expr_with_stack(ok, stack)),
                Box::new(self.lower_type_expr_with_stack(error, stack)),
            ),
        }
    }

    fn resolve_named_type(
        &mut self,
        name: &str,
        span: crustacean_source::SourceSpan,
        stack: &mut Vec<String>,
    ) -> Type {
        if let Some(resolved) = self.resolved_aliases.get(name) {
            return resolved.clone();
        }

        if self.alias_defs.contains_key(name) {
            if stack.iter().any(|item| item == name) {
                self.diagnostics.push(Diagnostic::at_span(
                    format!("cyclic type alias involving `{name}`"),
                    span,
                ));
                return Type::Nothing;
            }

            let target = self.alias_defs.get(name).cloned().expect("alias checked above");
            stack.push(name.to_string());
            let resolved = self.lower_type_expr_with_stack(&target, stack);
            stack.pop();
            self.resolved_aliases
                .insert(name.to_string(), resolved.clone());
            return resolved;
        }

        if self.record_names.contains(name) || self.enum_names.contains(name) {
            return Type::Named(name.to_string());
        }

        self.diagnostics
            .push(Diagnostic::at_span(format!("unknown type `{name}`"), span));
        Type::Nothing
    }

    fn resolve_type_name(&self, name: &str) -> String {
        match self.resolved_aliases.get(name) {
            Some(Type::Named(target)) => target.clone(),
            _ => name.to_string(),
        }
    }
}

#[derive(Debug, Clone, Default)]
struct Scope {
    locals: HashMap<String, LocalInfo>,
}

#[derive(Debug, Clone)]
struct LocalInfo {
    ty: Type,
    mutable: bool,
}

fn join_qualified_name(name: &ast::QualifiedName) -> String {
    name.0.join(".")
}

fn map_unary_op(op: &ast::UnaryOp) -> hir::UnaryOp {
    match op {
        ast::UnaryOp::Negate => hir::UnaryOp::Negate,
        ast::UnaryOp::Not => hir::UnaryOp::Not,
    }
}

fn map_binary_op(op: &ast::BinaryOp) -> hir::BinaryOp {
    match op {
        ast::BinaryOp::Add => hir::BinaryOp::Add,
        ast::BinaryOp::Subtract => hir::BinaryOp::Subtract,
        ast::BinaryOp::Multiply => hir::BinaryOp::Multiply,
        ast::BinaryOp::Divide => hir::BinaryOp::Divide,
        ast::BinaryOp::Equal => hir::BinaryOp::Equal,
        ast::BinaryOp::NotEqual => hir::BinaryOp::NotEqual,
        ast::BinaryOp::LessThan => hir::BinaryOp::LessThan,
        ast::BinaryOp::LessThanOrEqual => hir::BinaryOp::LessThanOrEqual,
        ast::BinaryOp::GreaterThan => hir::BinaryOp::GreaterThan,
        ast::BinaryOp::GreaterThanOrEqual => hir::BinaryOp::GreaterThanOrEqual,
        ast::BinaryOp::And => hir::BinaryOp::And,
        ast::BinaryOp::Or => hir::BinaryOp::Or,
    }
}

fn infer_type_bindings(parameters: &[Type], arguments: &[hir::Expr]) -> HashMap<String, Type> {
    let mut bindings = HashMap::new();
    for (parameter, argument) in parameters.iter().zip(arguments.iter()) {
        collect_type_bindings(parameter, &argument.ty, &mut bindings);
    }
    bindings
}

fn collect_type_bindings(parameter: &Type, argument: &Type, bindings: &mut HashMap<String, Type>) {
    match (parameter, argument) {
        (Type::TypeParam(name), argument) => {
            bindings.entry(name.clone()).or_insert_with(|| argument.clone());
        }
        (Type::List(expected), Type::List(actual))
        | (Type::Optional(expected), Type::Optional(actual)) => {
            collect_type_bindings(expected, actual, bindings);
        }
        (Type::Map(expected_key, expected_value), Type::Map(actual_key, actual_value))
        | (Type::Result(expected_key, expected_value), Type::Result(actual_key, actual_value)) => {
            collect_type_bindings(expected_key, actual_key, bindings);
            collect_type_bindings(expected_value, actual_value, bindings);
        }
        (Type::Applied(expected_name, expected_arguments), Type::Applied(actual_name, actual_arguments))
            if expected_name == actual_name =>
        {
            for (expected, actual) in expected_arguments.iter().zip(actual_arguments.iter()) {
                collect_type_bindings(expected, actual, bindings);
            }
        }
        _ => {}
    }
}

fn substitute_type(ty: &Type, bindings: &HashMap<String, Type>) -> Type {
    match ty {
        Type::TypeParam(name) => bindings.get(name).cloned().unwrap_or_else(|| ty.clone()),
        Type::List(inner) => Type::List(Box::new(substitute_type(inner, bindings))),
        Type::Map(key, value) => Type::Map(
            Box::new(substitute_type(key, bindings)),
            Box::new(substitute_type(value, bindings)),
        ),
        Type::Optional(inner) => Type::Optional(Box::new(substitute_type(inner, bindings))),
        Type::Result(ok, error) => Type::Result(
            Box::new(substitute_type(ok, bindings)),
            Box::new(substitute_type(error, bindings)),
        ),
        Type::Applied(name, arguments) => Type::Applied(
            name.clone(),
            arguments
                .iter()
                .map(|argument| substitute_type(argument, bindings))
                .collect(),
        ),
        _ => ty.clone(),
    }
}

fn infer_binary_type(op: &ast::BinaryOp, left: &Type, _right: &Type) -> Type {
    match op {
        ast::BinaryOp::Add
        | ast::BinaryOp::Subtract
        | ast::BinaryOp::Multiply
        | ast::BinaryOp::Divide => left.clone(),
        ast::BinaryOp::Equal
        | ast::BinaryOp::NotEqual
        | ast::BinaryOp::LessThan
        | ast::BinaryOp::LessThanOrEqual
        | ast::BinaryOp::GreaterThan
        | ast::BinaryOp::GreaterThanOrEqual
        | ast::BinaryOp::And
        | ast::BinaryOp::Or => Type::Boolean,
    }
}

fn block_guarantees_return(block: &hir::Block) -> bool {
    block
        .statements
        .iter()
        .any(statement_guarantees_return)
}

fn statement_guarantees_return(statement: &hir::Stmt) -> bool {
    match statement {
        hir::Stmt::Return { .. } => true,
        hir::Stmt::If {
            then_block,
            else_block,
            ..
        } => else_block
            .as_ref()
            .is_some_and(|else_block| block_guarantees_return(then_block) && block_guarantees_return(else_block)),
        hir::Stmt::Match { arms, .. } => !arms.is_empty() && arms.iter().all(|arm| block_guarantees_return(&arm.body)),
        _ => false,
    }
}

fn expected_optional_inner(expected: Option<&Type>) -> Option<&Type> {
    match expected {
        Some(Type::Optional(inner)) => Some(inner.as_ref()),
        _ => None,
    }
}

fn expected_result_ok(expected: Option<&Type>) -> Option<&Type> {
    match expected {
        Some(Type::Result(ok, _)) => Some(ok.as_ref()),
        _ => None,
    }
}

fn expected_result_error(expected: Option<&Type>) -> Option<&Type> {
    match expected {
        Some(Type::Result(_, error)) => Some(error.as_ref()),
        _ => None,
    }
}

fn builtin_kind(name: &str) -> Option<hir::BuiltinCallKind> {
    match name {
        "length" => Some(hir::BuiltinCallKind::Length),
        "contains" => Some(hir::BuiltinCallKind::Contains),
        "append" => Some(hir::BuiltinCallKind::Append),
        "toText" => Some(hir::BuiltinCallKind::ToText),
        "get" => Some(hir::BuiltinCallKind::Get),
        "isSome" => Some(hir::BuiltinCallKind::IsSome),
        "isNone" => Some(hir::BuiltinCallKind::IsNone),
        "valueOr" => Some(hir::BuiltinCallKind::ValueOr),
        "isOk" => Some(hir::BuiltinCallKind::IsOk),
        "isError" => Some(hir::BuiltinCallKind::IsError),
        _ => None,
    }
}

fn expect_argument_count(
    diagnostics: &mut Vec<Diagnostic>,
    name: &str,
    span: crustacean_source::SourceSpan,
    actual: usize,
    expected: usize,
) {
    if actual != expected {
        diagnostics.push(Diagnostic::at_span(
            format!(
                "`{name}` expected {} argument(s), found {}",
                expected, actual
            ),
            span,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::lower_program;
    use crustacean_hir::{BuiltinCallKind, ExprKind, Stmt};
    use crustacean_parser::parse_source;
    use crustacean_source::SourceFile;
    use crustacean_types::Type;

    #[test]
    fn lowers_result_returning_function() {
        let source = SourceFile::new(
            "test.crs",
            r#"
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
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);
        assert_eq!(lowered.module.functions.len(), 1);
    }

    #[test]
    fn reports_duplicate_parameters_with_line_numbers() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.bad

define function broken
    given value as integer
    and value as integer
    return integer
begin
    return value
end
"#,
        );

        let parsed = parse_source(&source);
        let lowered = lower_program(&parsed.program);

        assert!(
            lowered
                .diagnostics
                .iter()
                .any(|diag| diag.message.contains("duplicate parameter `value`") && diag.line == Some(6))
        );
    }

    #[test]
    fn reports_missing_return_when_not_all_paths_return() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.bad

define function classify
    given value as integer
    return text
begin
    if value > 0 then
        return "positive"
    end
end
"#,
        );

        let parsed = parse_source(&source);
        let lowered = lower_program(&parsed.program);

        assert!(
            lowered
                .diagnostics
                .iter()
                .any(|diag| diag.message.contains("not all code paths return a value") && diag.line == Some(4))
        );
    }

    #[test]
    fn lowers_aliases_and_v0_2_builtin_helpers() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.v0_2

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

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);
        assert_eq!(lowered.module.aliases.len(), 1);
        assert_eq!(
            lowered.module.aliases[0].target,
            Type::Map(Box::new(Type::Text), Box::new(Type::Integer))
        );

        let function = &lowered.module.functions[0];
        let [Stmt::Let { ty, value, .. }, Stmt::Return { value: Some(returned), .. }] =
            &function.body.statements[..]
        else {
            panic!("expected inferred let and return");
        };

        assert_eq!(*ty, Type::Optional(Box::new(Type::Integer)));
        assert!(matches!(
            value.kind,
            ExprKind::BuiltinCall {
                kind: BuiltinCallKind::Get,
                ..
            }
        ));
        assert!(matches!(
            returned.kind,
            ExprKind::BuiltinCall {
                kind: BuiltinCallKind::ValueOr,
                ..
            }
        ));
    }

    #[test]
    fn lowers_v0_3_generics_and_tagged_match() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.v0_3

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

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let first = &lowered.module.functions[0];
        assert_eq!(first.type_params, vec!["T"]);
        assert_eq!(
            first.return_type,
            Type::Optional(Box::new(Type::TypeParam(String::from("T"))))
        );

        let auth_enum = &lowered.module.enums[0];
        assert_eq!(auth_enum.variants[0].payload_type, Some(Type::Integer));
        assert_eq!(auth_enum.variants[2].payload_type, Some(Type::Text));

        let auth_code = &lowered.module.functions[1];
        let [Stmt::Match { arms, .. }] = &auth_code.body.statements[..] else {
            panic!("expected match statement");
        };
        assert_eq!(arms.len(), 3);
        assert!(matches!(
            arms[0].pattern.kind,
            crustacean_hir::MatchPatternKind::Variant {
                ref variant_name,
                binding: Some(_),
                ..
            } if variant_name == "success"
        ));
    }
}
