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
    is_pure: bool,
    runs_asynchronously: bool,
}

impl FunctionSignature {
    fn as_value_type(&self) -> Type {
        let return_type = if self.runs_asynchronously {
            Type::Task(Box::new(self.return_type.clone()))
        } else {
            self.return_type.clone()
        };
        Type::Function(self.parameters.clone(), Box::new(return_type))
    }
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
    allow_async_calls: usize,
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
            allow_async_calls: 0,
        };

        for record in builtin_http_records() {
            context.record_names.insert(record.name.clone());
            context.records.insert(record.name.clone(), record);
        }
        for record in builtin_file_records() {
            context.record_names.insert(record.name.clone());
            context.records.insert(record.name.clone(), record);
        }

        let mut names = HashMap::<String, usize>::new();
        for declaration in &program.declarations {
            match declaration {
                ast::Decl::Record(record) => {
                    if is_reserved_stdlib_name(&record.name) {
                        context.diagnostics.push(Diagnostic::at_span(
                            format!("`{}` is reserved by the standard library", record.name),
                            record.span,
                        ));
                    }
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
                    if is_reserved_stdlib_name(&function.name) {
                        context.diagnostics.push(Diagnostic::at_span(
                            format!("`{}` is reserved by the standard library", function.name),
                            function.span,
                        ));
                    }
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
                    if is_reserved_stdlib_name(&enm.name) {
                        context.diagnostics.push(Diagnostic::at_span(
                            format!("`{}` is reserved by the standard library", enm.name),
                            enm.span,
                        ));
                    }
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
                    if is_reserved_stdlib_name(&alias.name) {
                        context.diagnostics.push(Diagnostic::at_span(
                            format!("`{}` is reserved by the standard library", alias.name),
                            alias.span,
                        ));
                    }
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
                    if is_reserved_stdlib_name(&record.name) {
                        continue;
                    }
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
                    if is_reserved_stdlib_name(&function.name) {
                        continue;
                    }
                    let parameters = function
                        .parameters
                        .iter()
                        .map(|param| context.lower_type_expr(&param.ty))
                        .collect();
                    let return_type = context.lower_type_expr(&function.return_type);
                    context.functions.insert(
                        function.name.clone(),
                        FunctionSignature {
                            parameters,
                            return_type,
                            is_pure: function.is_pure,
                            runs_asynchronously: function.runs_asynchronously,
                        },
                    );
                }
                ast::Decl::Enum(enm) => {
                    if is_reserved_stdlib_name(&enm.name) {
                        continue;
                    }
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
                    if is_reserved_stdlib_name(&alias.name) {
                        continue;
                    }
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

        if program_uses_http_support(program) {
            module.records.extend(builtin_http_records());
        }
        if program_uses_file_support(program) {
            module.records.extend(builtin_file_records());
        }

        for declaration in &program.declarations {
            match declaration {
                ast::Decl::Record(record) => {
                    if is_reserved_stdlib_name(&record.name) {
                        continue;
                    }
                    if let Some(lowered) = self.records.get(&record.name).cloned() {
                        module.records.push(lowered);
                    }
                }
                ast::Decl::Enum(enm) => {
                    if is_reserved_stdlib_name(&enm.name) {
                        continue;
                    }
                    if let Some(lowered) = self.enums.get(&enm.name).cloned() {
                        module.enums.push(lowered);
                    }
                }
                ast::Decl::Function(function) => {
                    if is_reserved_stdlib_name(&function.name) {
                        continue;
                    }
                    module.functions.push(self.lower_function(function));
                }
                ast::Decl::Alias(alias) => {
                    if is_reserved_stdlib_name(&alias.name) {
                        continue;
                    }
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
        scope.in_async_function = function.runs_asynchronously;
        scope.in_pure_function = function.is_pure;
        for param in &parameters {
            scope.locals.insert(
                param.name.clone(),
                LocalInfo {
                    ty: param.ty.clone(),
                    mutable: false,
                },
            );
        }

        if function.is_pure && function.runs_asynchronously {
            self.diagnostics.push(Diagnostic::at_span(
                "function cannot declare both `effects pure` and `runs asynchronously`",
                function.span,
            ));
        }

        let external_binding = function
            .external_binding
            .as_ref()
            .and_then(|binding| self.lower_external_binding(binding));
        let body = if external_binding.is_some() {
            hir::Block {
                statements: Vec::new(),
            }
        } else {
            self.lower_block(&function.body, &mut scope, &return_type)
        };

        if external_binding.is_none() && return_type != Type::Nothing && !block_guarantees_return(&body) {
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
            is_pure: function.is_pure,
            runs_asynchronously: function.runs_asynchronously,
            external_binding,
            type_params: function.type_params.clone(),
            parameters,
            return_type,
            body,
        }
    }

    fn lower_external_binding(
        &mut self,
        binding: &ast::ExternalBindingDecl,
    ) -> Option<hir::ExternalBindingDecl> {
        if binding.path.0.len() < 2 {
            self.diagnostics.push(Diagnostic::at_span(
                "external binding paths must include a package alias and at least one member, such as `lodash.chunk`",
                binding.span,
            ));
            return None;
        }

        Some(hir::ExternalBindingDecl {
            package_alias: binding.path.0[0].clone(),
            member_path: binding.path.0[1..].to_vec(),
        })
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
            ast::Stmt::SetCollection {
                line,
                span,
                collection,
                access,
                index,
                value,
            } => {
                if scope.in_pure_function && matches!(access, ast::CollectionAccessKind::AtIndex | ast::CollectionAccessKind::Unknown)
                {
                    self.diagnostics.push(Diagnostic::at_span(
                        "list index updates are not allowed inside functions declared with `effects pure`",
                        *span,
                    ));
                }
                let lowered_collection = self.lower_expr(collection, scope, None);
                let (expected_index_type, expected_value_type) = match &lowered_collection.ty {
                    Type::List(item) => (Some(Type::Integer), Some((**item).clone())),
                    Type::Map(key, value) => (Some((**key).clone()), Some((**value).clone())),
                    other => {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "collection update requires a `list` or `map`, but found `{}`",
                                other.display_name()
                            ),
                            *span,
                        ));
                        (None, None)
                    }
                };

                let lowered_index =
                    self.lower_expr(index, scope, expected_index_type.as_ref());
                if let Some(expected_index_type) = &expected_index_type {
                    if !expected_index_type.is_assignable_from(&lowered_index.ty) {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "cannot use `{}` as collection selector of type `{}`",
                                lowered_index.ty.display_name(),
                                expected_index_type.display_name()
                            ),
                            *span,
                        ));
                    }
                }

                let lowered_value =
                    self.lower_expr(value, scope, expected_value_type.as_ref());
                if let Some(expected_value_type) = &expected_value_type {
                    if !expected_value_type.is_assignable_from(&lowered_value.ty) {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "cannot assign `{}` into collection value of type `{}`",
                                lowered_value.ty.display_name(),
                                expected_value_type.display_name()
                            ),
                            *span,
                        ));
                    }
                }

                let access = match access {
                    ast::CollectionAccessKind::AtIndex | ast::CollectionAccessKind::Unknown => {
                        hir::CollectionAccessKind::AtIndex
                    }
                    ast::CollectionAccessKind::ForKey => hir::CollectionAccessKind::ForKey,
                };

                hir::Stmt::SetCollection {
                    line: *line,
                    collection: lowered_collection,
                    access,
                    index: lowered_index,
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
            (ast::MatchPatternKind::Wildcard, _) => hir::MatchPatternKind::Wildcard,
            (ast::MatchPatternKind::Integer(value), Type::Integer) => {
                hir::MatchPatternKind::Integer(*value)
            }
            (ast::MatchPatternKind::Decimal(value), Type::Decimal) => {
                hir::MatchPatternKind::Decimal(value.clone())
            }
            (ast::MatchPatternKind::Boolean(value), Type::Boolean) => {
                hir::MatchPatternKind::Boolean(*value)
            }
            (ast::MatchPatternKind::Text(value), Type::Text) => {
                hir::MatchPatternKind::Text(value.clone())
            }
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
                hir::MatchPatternKind::Wildcard => String::from("*"),
                hir::MatchPatternKind::Integer(value) => value.to_string(),
                hir::MatchPatternKind::Decimal(value) => value.clone(),
                hir::MatchPatternKind::Boolean(value) => value.to_string(),
                hir::MatchPatternKind::Text(value) => format!("{value:?}"),
                hir::MatchPatternKind::Some(_) => String::from("some"),
                hir::MatchPatternKind::None => String::from("none"),
                hir::MatchPatternKind::Ok(_) => String::from("ok"),
                hir::MatchPatternKind::Error(_) => String::from("error"),
                hir::MatchPatternKind::Variant { variant_name, .. } => variant_name.clone(),
            })
            .collect::<HashSet<_>>();

        if covered.contains("*") {
            return;
        }

        let required = match subject_type {
            Type::Boolean => vec![String::from("true"), String::from("false")],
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
            ast::MatchPatternKind::Wildcard => String::from("any"),
            ast::MatchPatternKind::Integer(value) => value.to_string(),
            ast::MatchPatternKind::Decimal(value) => value.clone(),
            ast::MatchPatternKind::Boolean(value) => value.to_string(),
            ast::MatchPatternKind::Text(value) => format!("{value:?}"),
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
                    let signature = self.functions.get(name).cloned().unwrap();
                    return hir::Expr {
                        line: expr.line,
                        ty: signature.as_value_type(),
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
            ast::ExprKind::Pair { first, second } => {
                let (expected_first, expected_second) = match expected {
                    Some(Type::Pair(first, second)) => (Some(first.as_ref()), Some(second.as_ref())),
                    _ => (None, None),
                };
                let lowered_first = self.lower_expr(first, scope, expected_first);
                let lowered_second = self.lower_expr(second, scope, expected_second);
                let first_type = expected_first.cloned().unwrap_or_else(|| lowered_first.ty.clone());
                let second_type = expected_second
                    .cloned()
                    .unwrap_or_else(|| lowered_second.ty.clone());

                if let Some(expected_first) = expected_first {
                    if !expected_first.is_assignable_from(&lowered_first.ty) {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "pair first value mismatch: expected `{}`, found `{}`",
                                expected_first.display_name(),
                                lowered_first.ty.display_name()
                            ),
                            first.span,
                        ));
                    }
                }

                if let Some(expected_second) = expected_second {
                    if !expected_second.is_assignable_from(&lowered_second.ty) {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "pair second value mismatch: expected `{}`, found `{}`",
                                expected_second.display_name(),
                                lowered_second.ty.display_name()
                            ),
                            second.span,
                        ));
                    }
                }

                hir::Expr {
                    line: expr.line,
                    ty: Type::Pair(Box::new(first_type), Box::new(second_type)),
                    kind: hir::ExprKind::Pair {
                        first: Box::new(lowered_first),
                        second: Box::new(lowered_second),
                    },
                }
            }
            ast::ExprKind::Lambda {
                parameters,
                return_type,
                body,
            } => {
                let lowered_parameters: Vec<_> = parameters
                    .iter()
                    .map(|param| hir::ParamDecl {
                        line: param.line,
                        name: param.name.clone(),
                        ty: self.lower_type_expr(&param.ty),
                    })
                    .collect();
                let lowered_return_type = self.lower_type_expr(return_type);
                let mut lambda_scope = scope.clone();
                lambda_scope.in_async_function = false;
                lambda_scope.in_pure_function = scope.in_pure_function;
                for parameter in &lowered_parameters {
                    lambda_scope.locals.insert(
                        parameter.name.clone(),
                        LocalInfo {
                            ty: parameter.ty.clone(),
                            mutable: false,
                        },
                    );
                }
                let lowered_body = self.lower_expr(body, &lambda_scope, Some(&lowered_return_type));
                if !lowered_return_type.is_assignable_from(&lowered_body.ty) {
                    self.diagnostics.push(Diagnostic::at_span(
                        format!(
                            "lambda body type mismatch: expected `{}`, found `{}`",
                            lowered_return_type.display_name(),
                            lowered_body.ty.display_name()
                        ),
                        expr.span,
                    ));
                }
                hir::Expr {
                    line: expr.line,
                    ty: Type::Function(
                        lowered_parameters
                            .iter()
                            .map(|parameter| parameter.ty.clone())
                            .collect(),
                        Box::new(lowered_return_type.clone()),
                    ),
                    kind: hir::ExprKind::Lambda {
                        parameters: lowered_parameters,
                        return_type: lowered_return_type,
                        body: Box::new(lowered_body),
                    },
                }
            }
            ast::ExprKind::Wait { expr: inner } => {
                if scope.in_pure_function {
                    self.diagnostics.push(Diagnostic::at_span(
                        "`wait for` is not allowed inside functions declared with `effects pure`",
                        expr.span,
                    ));
                }
                if !scope.in_async_function {
                    self.diagnostics.push(Diagnostic::at_span(
                        "`wait for` is only allowed inside functions marked `runs asynchronously`",
                        expr.span,
                    ));
                }
                let lowered_inner = self.lower_wait_operand(inner, scope);
                match &lowered_inner.ty {
                    Type::Task(result) => hir::Expr {
                        line: expr.line,
                        ty: result.as_ref().clone(),
                        kind: hir::ExprKind::Wait {
                            expr: Box::new(lowered_inner),
                        },
                    },
                    other => {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "`wait for` requires `task of T`, found `{}`",
                                other.display_name()
                            ),
                            expr.span,
                        ));
                        hir::Expr {
                            line: expr.line,
                            ty: Type::Nothing,
                            kind: hir::ExprKind::Wait {
                                expr: Box::new(lowered_inner),
                            },
                        }
                    }
                }
            }
            ast::ExprKind::Call {
                callee,
                arguments,
                asynchronously,
            } => {
                if let ast::ExprKind::Name(name) = &callee.kind {
                    if let Some(kind) = builtin_kind(name) {
                        return self.lower_builtin_call(kind, name, expr, arguments, scope);
                    }
                }

                let lowered_callee = self.lower_expr(callee, scope, None);
                let signature = match &callee.kind {
                    ast::ExprKind::Name(name) => self
                        .functions
                        .get(name)
                        .cloned()
                        .or_else(|| function_signature_from_type(&lowered_callee.ty)),
                    _ => function_signature_from_type(&lowered_callee.ty),
                };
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
                    if scope.in_pure_function && !signature.is_pure {
                        self.diagnostics.push(Diagnostic::at_span(
                            "pure functions may only call functions declared with `effects pure`",
                            expr.span,
                        ));
                    }
                } else if scope.in_pure_function {
                    self.diagnostics.push(Diagnostic::at_span(
                        "pure functions may not call function values whose purity is unknown",
                        expr.span,
                    ));
                }

                let ty = match signature.as_ref() {
                    Some(item) => {
                        let bindings = infer_type_bindings(&item.parameters, &lowered_arguments);
                        let result = substitute_type(&item.return_type, &bindings);
                        if item.runs_asynchronously {
                            if *asynchronously {
                                Type::Task(Box::new(result))
                            } else if self.allow_async_calls == 0 {
                                self.diagnostics.push(Diagnostic::at_span(
                                    format!(
                                        "async function `{}` must be used with `wait for call ...` or `call ... asynchronously`",
                                        match &callee.kind {
                                            ast::ExprKind::Name(name) => name.as_str(),
                                            _ => "<call>",
                                        }
                                    ),
                                    expr.span,
                                ));
                                Type::Task(Box::new(result))
                            } else {
                                Type::Task(Box::new(result))
                            }
                        } else if *asynchronously {
                            self.diagnostics.push(Diagnostic::at_span(
                                "`call ... asynchronously` requires a function declared with `runs asynchronously`",
                                expr.span,
                            ));
                            Type::Task(Box::new(result))
                        } else {
                            result
                        }
                    }
                    None => {
                        if *asynchronously {
                            self.diagnostics.push(Diagnostic::at_span(
                                "`call ... asynchronously` requires a function declared with `runs asynchronously`",
                                expr.span,
                            ));
                            Type::Task(Box::new(Type::Nothing))
                        } else {
                            Type::Nothing
                        }
                    }
                };
                hir::Expr {
                    line: expr.line,
                    ty,
                    kind: hir::ExprKind::Call {
                        callee: Box::new(lowered_callee),
                        arguments: lowered_arguments,
                        asynchronously: *asynchronously,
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
            ast::ExprKind::Index { base, index, .. } => {
                if scope.in_pure_function {
                    self.diagnostics.push(Diagnostic::at_span(
                        "direct indexing is not allowed inside functions declared with `effects pure`; use `get(...)` instead",
                        expr.span,
                    ));
                }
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

    fn lower_wait_operand(&mut self, expr: &ast::Expr, scope: &Scope) -> hir::Expr {
        self.allow_async_calls += 1;
        let lowered = self.lower_expr(expr, scope, None);
        self.allow_async_calls -= 1;
        lowered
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
            hir::BuiltinCallKind::ToJson => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 1);
                if let Some(argument) = lowered_arguments.first() {
                    if !type_is_json_encodable(&argument.ty) {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "`toJson` requires a JSON-compatible value, found `{}`",
                                argument.ty.display_name()
                            ),
                            arguments[0].span,
                        ));
                    }
                }
                Type::Text
            }
            hir::BuiltinCallKind::SendHttp => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 2);
                if scope.in_pure_function {
                    self.diagnostics.push(Diagnostic::at_span(
                        "`sendHttp` is not allowed inside functions declared with `effects pure`",
                        expr.span,
                    ));
                }
                if let Some(client) = lowered_arguments.first()
                    && !is_http_client_type(&client.ty)
                {
                    self.diagnostics.push(Diagnostic::at_span(
                        format!(
                            "`sendHttp` requires `httpClient` as the first argument, found `{}`",
                            client.ty.display_name()
                        ),
                        arguments[0].span,
                    ));
                }
                if let Some(request) = lowered_arguments.get(1)
                    && !is_http_request_type(&request.ty)
                {
                    self.diagnostics.push(Diagnostic::at_span(
                        format!(
                            "`sendHttp` requires `httpRequest` as the second argument, found `{}`",
                            request.ty.display_name()
                        ),
                        arguments[1].span,
                    ));
                }
                Type::Result(
                    Box::new(Type::Named(String::from("httpResponse"))),
                    Box::new(Type::Text),
                )
            }
            hir::BuiltinCallKind::ReadTextFile => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 2);
                if scope.in_pure_function {
                    self.diagnostics.push(Diagnostic::at_span(
                        "`readTextFile` is not allowed inside functions declared with `effects pure`",
                        expr.span,
                    ));
                }
                if let Some(file_system) = lowered_arguments.first()
                    && !is_file_system_type(&file_system.ty)
                {
                    self.diagnostics.push(Diagnostic::at_span(
                        format!(
                            "`readTextFile` requires `fileSystem` as the first argument, found `{}`",
                            file_system.ty.display_name()
                        ),
                        arguments[0].span,
                    ));
                }
                if let Some(path) = lowered_arguments.get(1)
                    && path.ty != Type::Text
                {
                    self.diagnostics.push(Diagnostic::at_span(
                        format!(
                            "`readTextFile` requires `text` path as the second argument, found `{}`",
                            path.ty.display_name()
                        ),
                        arguments[1].span,
                    ));
                }
                Type::Result(Box::new(Type::Text), Box::new(Type::Text))
            }
            hir::BuiltinCallKind::StartsWith | hir::BuiltinCallKind::EndsWith => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 2);
                if let Some(value) = lowered_arguments.first() {
                    if value.ty != Type::Text {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!("`{name}` requires `text`, found `{}`", value.ty.display_name()),
                            arguments[0].span,
                        ));
                    }
                }
                if let Some(value) = lowered_arguments.get(1) {
                    if value.ty != Type::Text {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!("`{name}` requires `text`, found `{}`", value.ty.display_name()),
                            arguments[1].span,
                        ));
                    }
                }
                Type::Boolean
            }
            hir::BuiltinCallKind::Trim => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 1);
                if let Some(argument) = lowered_arguments.first() {
                    if argument.ty != Type::Text {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!("`trim` requires `text`, found `{}`", argument.ty.display_name()),
                            arguments[0].span,
                        ));
                    }
                }
                Type::Text
            }
            hir::BuiltinCallKind::Join => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 2);
                if let Some(argument) = lowered_arguments.first() {
                    match &argument.ty {
                        Type::List(item) if item.as_ref() == &Type::Text => {}
                        other => {
                            self.diagnostics.push(Diagnostic::at_span(
                                format!("`join` requires `list of text`, found `{}`", other.display_name()),
                                arguments[0].span,
                            ));
                        }
                    }
                }
                if let Some(separator) = lowered_arguments.get(1) {
                    if separator.ty != Type::Text {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "`join(list of text, separator)` requires `text` separator, found `{}`",
                                separator.ty.display_name()
                            ),
                            arguments[1].span,
                        ));
                    }
                }
                Type::Text
            }
            hir::BuiltinCallKind::Uppercase | hir::BuiltinCallKind::Lowercase => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 1);
                if let Some(argument) = lowered_arguments.first() {
                    if argument.ty != Type::Text {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!("`{name}` requires `text`, found `{}`", argument.ty.display_name()),
                            arguments[0].span,
                        ));
                    }
                }
                Type::Text
            }
            hir::BuiltinCallKind::Split => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 2);
                if let Some(value) = lowered_arguments.first() {
                    if value.ty != Type::Text {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!("`split` requires `text`, found `{}`", value.ty.display_name()),
                            arguments[0].span,
                        ));
                    }
                }
                if let Some(separator) = lowered_arguments.get(1) {
                    if separator.ty != Type::Text {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "`split(text, separator)` requires `text` separator, found `{}`",
                                separator.ty.display_name()
                            ),
                            arguments[1].span,
                        ));
                    }
                }
                Type::List(Box::new(Type::Text))
            }
            hir::BuiltinCallKind::ReplaceAll => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 3);
                for (index, argument) in lowered_arguments.iter().enumerate().take(3) {
                    if argument.ty != Type::Text {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "`replaceAll` requires `text` arguments, found `{}`",
                                argument.ty.display_name()
                            ),
                            arguments[index].span,
                        ));
                    }
                }
                Type::Text
            }
            hir::BuiltinCallKind::CurrentUnixSeconds
            | hir::BuiltinCallKind::CurrentUnixMilliseconds => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 0);
                if scope.in_pure_function {
                    self.diagnostics.push(Diagnostic::at_span(
                        format!("`{name}` is not allowed inside functions declared with `effects pure`"),
                        expr.span,
                    ));
                }
                Type::Integer
            }
            hir::BuiltinCallKind::Absolute => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 1);
                match lowered_arguments.first().map(|arg| &arg.ty) {
                    Some(Type::Integer) => Type::Integer,
                    Some(Type::Decimal) => Type::Decimal,
                    Some(other) => {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!("`absolute` requires `integer` or `decimal`, found `{}`", other.display_name()),
                            arguments[0].span,
                        ));
                        Type::Nothing
                    }
                    None => Type::Nothing,
                }
            }
            hir::BuiltinCallKind::Minimum | hir::BuiltinCallKind::Maximum => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 2);
                match (
                    lowered_arguments.first().map(|arg| &arg.ty),
                    lowered_arguments.get(1).map(|arg| &arg.ty),
                ) {
                    (Some(Type::Integer), Some(Type::Integer)) => Type::Integer,
                    (Some(Type::Decimal), Some(Type::Decimal)) => Type::Decimal,
                    (Some(left), Some(right)) => {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!(
                                "`{name}` requires both arguments to be `integer` or both to be `decimal`, found `{}` and `{}`",
                                left.display_name(),
                                right.display_name()
                            ),
                            expr.span,
                        ));
                        Type::Nothing
                    }
                    _ => Type::Nothing,
                }
            }
            hir::BuiltinCallKind::Transform => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 2);
                if scope.in_pure_function && let Some(callback) = arguments.get(1) {
                    match &callback.kind {
                        ast::ExprKind::Lambda { .. } => {}
                        ast::ExprKind::Name(name) => {
                            if !self.functions.get(name).is_some_and(|signature| signature.is_pure) {
                                self.diagnostics.push(Diagnostic::at_span(
                                    "pure functions may only pass functions declared with `effects pure` to `transform`",
                                    callback.span,
                                ));
                            }
                        }
                        _ => {
                            self.diagnostics.push(Diagnostic::at_span(
                                "pure functions may not pass function values with unknown purity to `transform`",
                                callback.span,
                            ));
                        }
                    }
                }
                match (
                    lowered_arguments.first().map(|arg| &arg.ty),
                    lowered_arguments.get(1).and_then(|arg| function_signature_from_type(&arg.ty)),
                ) {
                    (Some(Type::List(item)), Some(signature)) => {
                        if signature.parameters.len() != 1 {
                            self.diagnostics.push(Diagnostic::at_span(
                                "`transform(list, function)` requires a function taking exactly one parameter",
                                arguments[1].span,
                            ));
                            Type::List(Box::new(signature.return_type))
                        } else {
                            let parameter = &signature.parameters[0];
                            if !parameter.is_assignable_from(item) {
                                self.diagnostics.push(Diagnostic::at_span(
                                    format!(
                                        "`transform(list, function)` requires a function taking `{}`, found `{}`",
                                        item.display_name(),
                                        parameter.display_name()
                                    ),
                                    arguments[1].span,
                                ));
                            }
                            Type::List(Box::new(signature.return_type))
                        }
                    }
                    (Some(Type::List(_)), None) => {
                        self.diagnostics.push(Diagnostic::at_span(
                            "`transform(list, function)` requires a function value as the second argument",
                            expr.span,
                        ));
                        Type::List(Box::new(Type::Nothing))
                    }
                    (Some(other), _) => {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!("`transform` requires `list`, found `{}`", other.display_name()),
                            arguments[0].span,
                        ));
                        Type::Nothing
                    }
                    _ => Type::Nothing,
                }
            }
            hir::BuiltinCallKind::Filter => {
                expect_argument_count(&mut self.diagnostics, name, expr.span, arguments.len(), 2);
                if scope.in_pure_function && let Some(callback) = arguments.get(1) {
                    match &callback.kind {
                        ast::ExprKind::Lambda { .. } => {}
                        ast::ExprKind::Name(name) => {
                            if !self.functions.get(name).is_some_and(|signature| signature.is_pure) {
                                self.diagnostics.push(Diagnostic::at_span(
                                    "pure functions may only pass functions declared with `effects pure` to `filter`",
                                    callback.span,
                                ));
                            }
                        }
                        _ => {
                            self.diagnostics.push(Diagnostic::at_span(
                                "pure functions may not pass function values with unknown purity to `filter`",
                                callback.span,
                            ));
                        }
                    }
                }
                match (
                    lowered_arguments.first().map(|arg| &arg.ty),
                    lowered_arguments.get(1).and_then(|arg| function_signature_from_type(&arg.ty)),
                ) {
                    (Some(Type::List(item)), Some(signature)) => {
                        if signature.parameters.len() != 1 {
                            self.diagnostics.push(Diagnostic::at_span(
                                "`filter(list, function)` requires a function taking exactly one parameter",
                                arguments[1].span,
                            ));
                        } else {
                            let parameter = &signature.parameters[0];
                            if !parameter.is_assignable_from(item) {
                                self.diagnostics.push(Diagnostic::at_span(
                                    format!(
                                        "`filter(list, function)` requires a function taking `{}`, found `{}`",
                                        item.display_name(),
                                        parameter.display_name()
                                    ),
                                    arguments[1].span,
                                ));
                            }
                        }
                        if signature.return_type != Type::Boolean {
                            self.diagnostics.push(Diagnostic::at_span(
                                format!(
                                    "`filter(list, function)` requires a function returning `boolean`, found `{}`",
                                    signature.return_type.display_name()
                                ),
                                arguments[1].span,
                            ));
                        }
                        Type::List(item.clone())
                    }
                    (Some(Type::List(_)), None) => {
                        self.diagnostics.push(Diagnostic::at_span(
                            "`filter(list, function)` requires a function value as the second argument",
                            expr.span,
                        ));
                        Type::List(Box::new(Type::Nothing))
                    }
                    (Some(other), _) => {
                        self.diagnostics.push(Diagnostic::at_span(
                            format!("`filter` requires `list`, found `{}`", other.display_name()),
                            arguments[0].span,
                        ));
                        Type::Nothing
                    }
                    _ => Type::Nothing,
                }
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
            Type::Pair(first, second) => match member {
                "first" => first.as_ref().clone(),
                "second" => second.as_ref().clone(),
                _ => {
                    self.diagnostics.push(Diagnostic::at_span(
                        format!(
                            "type `{}` does not have a member named `{member}`",
                            base_type.display_name()
                        ),
                        span,
                    ));
                    Type::Nothing
                }
            },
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
            ast::TypeExprKind::Function {
                parameters,
                return_type,
            } => Type::Function(
                parameters
                    .iter()
                    .map(|parameter| self.lower_type_expr_with_stack(parameter, stack))
                    .collect(),
                Box::new(self.lower_type_expr_with_stack(return_type, stack)),
            ),
            ast::TypeExprKind::Pair(first, second) => Type::Pair(
                Box::new(self.lower_type_expr_with_stack(first, stack)),
                Box::new(self.lower_type_expr_with_stack(second, stack)),
            ),
            ast::TypeExprKind::Task(inner) => {
                Type::Task(Box::new(self.lower_type_expr_with_stack(inner, stack)))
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
    in_async_function: bool,
    in_pure_function: bool,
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
        (Type::Function(expected_params, expected_return), Type::Function(actual_params, actual_return))
            if expected_params.len() == actual_params.len() =>
        {
            for (expected, actual) in expected_params.iter().zip(actual_params.iter()) {
                collect_type_bindings(expected, actual, bindings);
            }
            collect_type_bindings(expected_return, actual_return, bindings);
        }
        (Type::Pair(expected_first, expected_second), Type::Pair(actual_first, actual_second)) => {
            collect_type_bindings(expected_first, actual_first, bindings);
            collect_type_bindings(expected_second, actual_second, bindings);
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
        Type::Function(parameters, return_type) => Type::Function(
            parameters
                .iter()
                .map(|parameter| substitute_type(parameter, bindings))
                .collect(),
            Box::new(substitute_type(return_type, bindings)),
        ),
        Type::Pair(first, second) => Type::Pair(
            Box::new(substitute_type(first, bindings)),
            Box::new(substitute_type(second, bindings)),
        ),
        Type::Task(inner) => Type::Task(Box::new(substitute_type(inner, bindings))),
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

fn function_signature_from_type(ty: &Type) -> Option<FunctionSignature> {
    match ty {
        Type::Function(parameters, return_type) => Some(FunctionSignature {
            parameters: parameters.clone(),
            return_type: return_type.as_ref().clone(),
                is_pure: false,
            runs_asynchronously: false,
        }),
        _ => None,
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
        "toJson" => Some(hir::BuiltinCallKind::ToJson),
        "sendHttp" => Some(hir::BuiltinCallKind::SendHttp),
        "readTextFile" => Some(hir::BuiltinCallKind::ReadTextFile),
        "startsWith" => Some(hir::BuiltinCallKind::StartsWith),
        "endsWith" => Some(hir::BuiltinCallKind::EndsWith),
        "trim" => Some(hir::BuiltinCallKind::Trim),
        "join" => Some(hir::BuiltinCallKind::Join),
        "uppercase" => Some(hir::BuiltinCallKind::Uppercase),
        "lowercase" => Some(hir::BuiltinCallKind::Lowercase),
        "split" => Some(hir::BuiltinCallKind::Split),
        "replaceAll" => Some(hir::BuiltinCallKind::ReplaceAll),
        "currentUnixSeconds" => Some(hir::BuiltinCallKind::CurrentUnixSeconds),
        "currentUnixMilliseconds" => Some(hir::BuiltinCallKind::CurrentUnixMilliseconds),
        "absolute" => Some(hir::BuiltinCallKind::Absolute),
        "minimum" => Some(hir::BuiltinCallKind::Minimum),
        "maximum" => Some(hir::BuiltinCallKind::Maximum),
        "transform" => Some(hir::BuiltinCallKind::Transform),
        "filter" => Some(hir::BuiltinCallKind::Filter),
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

fn is_reserved_stdlib_name(name: &str) -> bool {
    matches!(
        name,
        "httpClient"
            | "httpRequest"
            | "httpResponse"
            | "sendHttp"
            | "fileSystem"
            | "readTextFile"
    )
}

fn is_http_client_type(ty: &Type) -> bool {
    matches!(ty, Type::Named(name) if name == "httpClient")
}

fn is_http_request_type(ty: &Type) -> bool {
    matches!(ty, Type::Named(name) if name == "httpRequest")
}

fn is_file_system_type(ty: &Type) -> bool {
    matches!(ty, Type::Named(name) if name == "fileSystem")
}

fn builtin_http_records() -> Vec<hir::RecordDecl> {
    let headers_type = Type::Map(Box::new(Type::Text), Box::new(Type::Text));
    vec![
        hir::RecordDecl {
            line: 0,
            name: String::from("httpClient"),
            exported: false,
            type_params: Vec::new(),
            fields: vec![hir::FieldDecl {
                line: 0,
                name: String::from("baseUrl"),
                ty: Type::Text,
            }],
        },
        hir::RecordDecl {
            line: 0,
            name: String::from("httpRequest"),
            exported: false,
            type_params: Vec::new(),
            fields: vec![
                hir::FieldDecl {
                    line: 0,
                    name: String::from("method"),
                    ty: Type::Text,
                },
                hir::FieldDecl {
                    line: 0,
                    name: String::from("path"),
                    ty: Type::Text,
                },
                hir::FieldDecl {
                    line: 0,
                    name: String::from("headers"),
                    ty: headers_type.clone(),
                },
                hir::FieldDecl {
                    line: 0,
                    name: String::from("body"),
                    ty: Type::Text,
                },
            ],
        },
        hir::RecordDecl {
            line: 0,
            name: String::from("httpResponse"),
            exported: false,
            type_params: Vec::new(),
            fields: vec![
                hir::FieldDecl {
                    line: 0,
                    name: String::from("status"),
                    ty: Type::Integer,
                },
                hir::FieldDecl {
                    line: 0,
                    name: String::from("headers"),
                    ty: headers_type,
                },
                hir::FieldDecl {
                    line: 0,
                    name: String::from("body"),
                    ty: Type::Text,
                },
            ],
        },
    ]
}

fn builtin_file_records() -> Vec<hir::RecordDecl> {
    vec![hir::RecordDecl {
        line: 0,
        name: String::from("fileSystem"),
        exported: false,
        type_params: Vec::new(),
        fields: vec![hir::FieldDecl {
            line: 0,
            name: String::from("basePath"),
            ty: Type::Text,
        }],
    }]
}

fn program_uses_http_support(program: &ast::Program) -> bool {
    program.declarations.iter().any(decl_uses_http_support)
}

fn program_uses_file_support(program: &ast::Program) -> bool {
    program.declarations.iter().any(decl_uses_file_support)
}

fn decl_uses_http_support(decl: &ast::Decl) -> bool {
    match decl {
        ast::Decl::Function(function) => {
            function.parameters.iter().any(|param| type_expr_uses_http(&param.ty))
                || type_expr_uses_http(&function.return_type)
                || block_uses_http_support(&function.body)
        }
        ast::Decl::Record(record) => record.fields.iter().any(|field| type_expr_uses_http(&field.ty)),
        ast::Decl::Enum(enm) => enm
            .variants
            .iter()
            .any(|variant| variant.payload_type.as_ref().is_some_and(type_expr_uses_http)),
        ast::Decl::Alias(alias) => type_expr_uses_http(&alias.target),
    }
}

fn decl_uses_file_support(decl: &ast::Decl) -> bool {
    match decl {
        ast::Decl::Function(function) => {
            function.parameters.iter().any(|param| type_expr_uses_file(&param.ty))
                || type_expr_uses_file(&function.return_type)
                || block_uses_file_support(&function.body)
        }
        ast::Decl::Record(record) => record.fields.iter().any(|field| type_expr_uses_file(&field.ty)),
        ast::Decl::Enum(enm) => enm
            .variants
            .iter()
            .any(|variant| variant.payload_type.as_ref().is_some_and(type_expr_uses_file)),
        ast::Decl::Alias(alias) => type_expr_uses_file(&alias.target),
    }
}

fn type_expr_uses_http(ty: &ast::TypeExpr) -> bool {
    match &ty.kind {
        ast::TypeExprKind::Primitive(_) => false,
        ast::TypeExprKind::Named { name, arguments } => {
            let joined = join_qualified_name(name);
            matches!(joined.as_str(), "httpClient" | "httpRequest" | "httpResponse")
                || arguments.iter().any(type_expr_uses_http)
        }
        ast::TypeExprKind::Function {
            parameters,
            return_type,
        } => parameters.iter().any(type_expr_uses_http) || type_expr_uses_http(return_type),
        ast::TypeExprKind::Pair(first, second)
        | ast::TypeExprKind::Map(first, second)
        | ast::TypeExprKind::Result(first, second) => {
            type_expr_uses_http(first) || type_expr_uses_http(second)
        }
        ast::TypeExprKind::Task(inner)
        | ast::TypeExprKind::List(inner)
        | ast::TypeExprKind::Optional(inner) => type_expr_uses_http(inner),
    }
}

fn type_expr_uses_file(ty: &ast::TypeExpr) -> bool {
    match &ty.kind {
        ast::TypeExprKind::Primitive(_) => false,
        ast::TypeExprKind::Named { name, arguments } => {
            let joined = join_qualified_name(name);
            joined == "fileSystem" || arguments.iter().any(type_expr_uses_file)
        }
        ast::TypeExprKind::Function {
            parameters,
            return_type,
        } => parameters.iter().any(type_expr_uses_file) || type_expr_uses_file(return_type),
        ast::TypeExprKind::Pair(first, second)
        | ast::TypeExprKind::Map(first, second)
        | ast::TypeExprKind::Result(first, second) => {
            type_expr_uses_file(first) || type_expr_uses_file(second)
        }
        ast::TypeExprKind::Task(inner)
        | ast::TypeExprKind::List(inner)
        | ast::TypeExprKind::Optional(inner) => type_expr_uses_file(inner),
    }
}

fn block_uses_http_support(block: &ast::Block) -> bool {
    block.statements.iter().any(stmt_uses_http_support)
}

fn block_uses_file_support(block: &ast::Block) -> bool {
    block.statements.iter().any(stmt_uses_file_support)
}

fn stmt_uses_http_support(statement: &ast::Stmt) -> bool {
    match statement {
        ast::Stmt::Let { ty, value, .. } => {
            ty.as_ref().is_some_and(type_expr_uses_http) || expr_uses_http_support(value)
        }
        ast::Stmt::Set { value, .. } => expr_uses_http_support(value),
        ast::Stmt::SetCollection {
            collection,
            index,
            value,
            ..
        } => {
            expr_uses_http_support(collection)
                || expr_uses_http_support(index)
                || expr_uses_http_support(value)
        }
        ast::Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expr_uses_http_support(condition)
                || block_uses_http_support(then_block)
                || else_block.as_ref().is_some_and(block_uses_http_support)
        }
        ast::Stmt::While { condition, body, .. } => {
            expr_uses_http_support(condition) || block_uses_http_support(body)
        }
        ast::Stmt::ForEach { iterable, body, .. } => {
            expr_uses_http_support(iterable) || block_uses_http_support(body)
        }
        ast::Stmt::Return { value, .. } => value.as_ref().is_some_and(expr_uses_http_support),
        ast::Stmt::Match { subject, arms, .. } => {
            expr_uses_http_support(subject)
                || arms
                    .iter()
                    .any(|arm| block_uses_http_support(&arm.body))
        }
        ast::Stmt::Expr { expr, .. } => expr_uses_http_support(expr),
    }
}

fn stmt_uses_file_support(statement: &ast::Stmt) -> bool {
    match statement {
        ast::Stmt::Let { ty, value, .. } => {
            ty.as_ref().is_some_and(type_expr_uses_file) || expr_uses_file_support(value)
        }
        ast::Stmt::Set { value, .. } => expr_uses_file_support(value),
        ast::Stmt::SetCollection {
            collection,
            index,
            value,
            ..
        } => {
            expr_uses_file_support(collection)
                || expr_uses_file_support(index)
                || expr_uses_file_support(value)
        }
        ast::Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expr_uses_file_support(condition)
                || block_uses_file_support(then_block)
                || else_block.as_ref().is_some_and(block_uses_file_support)
        }
        ast::Stmt::While { condition, body, .. } => {
            expr_uses_file_support(condition) || block_uses_file_support(body)
        }
        ast::Stmt::ForEach { iterable, body, .. } => {
            expr_uses_file_support(iterable) || block_uses_file_support(body)
        }
        ast::Stmt::Return { value, .. } => value.as_ref().is_some_and(expr_uses_file_support),
        ast::Stmt::Match { subject, arms, .. } => {
            expr_uses_file_support(subject)
                || arms.iter().any(|arm| block_uses_file_support(&arm.body))
        }
        ast::Stmt::Expr { expr, .. } => expr_uses_file_support(expr),
    }
}

fn expr_uses_http_support(expr: &ast::Expr) -> bool {
    match &expr.kind {
        ast::ExprKind::Name(name) => name == "sendHttp",
        ast::ExprKind::Call { callee, arguments, .. } => {
            expr_uses_http_support(callee)
                || arguments.iter().any(expr_uses_http_support)
        }
        ast::ExprKind::List(items) => items.iter().any(expr_uses_http_support),
        ast::ExprKind::Map(entries) => entries
            .iter()
            .any(|entry| expr_uses_http_support(&entry.key) || expr_uses_http_support(&entry.value)),
        ast::ExprKind::Pair { first, second } => {
            expr_uses_http_support(first) || expr_uses_http_support(second)
        }
        ast::ExprKind::Lambda { parameters, return_type, body } => {
            parameters.iter().any(|parameter| type_expr_uses_http(&parameter.ty))
                || type_expr_uses_http(return_type)
                || expr_uses_http_support(body)
        }
        ast::ExprKind::Wait { expr } => expr_uses_http_support(expr),
        ast::ExprKind::Member { base, .. } => expr_uses_http_support(base),
        ast::ExprKind::Index { base, index, .. } => {
            expr_uses_http_support(base) || expr_uses_http_support(index)
        }
        ast::ExprKind::Unary { expr, .. } => expr_uses_http_support(expr),
        ast::ExprKind::Binary { left, right, .. } => {
            expr_uses_http_support(left) || expr_uses_http_support(right)
        }
        ast::ExprKind::RecordLiteral {
            type_name,
            type_arguments,
            fields,
        } => {
            matches!(
                type_name.as_str(),
                "httpClient" | "httpRequest" | "httpResponse"
            ) || type_arguments.iter().any(type_expr_uses_http)
                || fields.iter().any(|field| expr_uses_http_support(&field.value))
        }
        ast::ExprKind::Some(value)
        | ast::ExprKind::Ok(value)
        | ast::ExprKind::Error(value) => expr_uses_http_support(value),
        ast::ExprKind::Integer(_)
        | ast::ExprKind::Decimal(_)
        | ast::ExprKind::Boolean(_)
        | ast::ExprKind::Text(_)
        | ast::ExprKind::EnumValue { .. }
        | ast::ExprKind::None => false,
    }
}

fn expr_uses_file_support(expr: &ast::Expr) -> bool {
    match &expr.kind {
        ast::ExprKind::Name(name) => name == "readTextFile",
        ast::ExprKind::Call { callee, arguments, .. } => {
            expr_uses_file_support(callee)
                || arguments.iter().any(expr_uses_file_support)
        }
        ast::ExprKind::List(items) => items.iter().any(expr_uses_file_support),
        ast::ExprKind::Map(entries) => entries
            .iter()
            .any(|entry| expr_uses_file_support(&entry.key) || expr_uses_file_support(&entry.value)),
        ast::ExprKind::Pair { first, second } => {
            expr_uses_file_support(first) || expr_uses_file_support(second)
        }
        ast::ExprKind::Lambda { parameters, return_type, body } => {
            parameters.iter().any(|parameter| type_expr_uses_file(&parameter.ty))
                || type_expr_uses_file(return_type)
                || expr_uses_file_support(body)
        }
        ast::ExprKind::Wait { expr } => expr_uses_file_support(expr),
        ast::ExprKind::Member { base, .. } => expr_uses_file_support(base),
        ast::ExprKind::Index { base, index, .. } => {
            expr_uses_file_support(base) || expr_uses_file_support(index)
        }
        ast::ExprKind::Unary { expr, .. } => expr_uses_file_support(expr),
        ast::ExprKind::Binary { left, right, .. } => {
            expr_uses_file_support(left) || expr_uses_file_support(right)
        }
        ast::ExprKind::RecordLiteral {
            type_name,
            type_arguments,
            fields,
        } => {
            type_name == "fileSystem"
                || type_arguments.iter().any(type_expr_uses_file)
                || fields.iter().any(|field| expr_uses_file_support(&field.value))
        }
        ast::ExprKind::Some(value)
        | ast::ExprKind::Ok(value)
        | ast::ExprKind::Error(value) => expr_uses_file_support(value),
        ast::ExprKind::Integer(_)
        | ast::ExprKind::Decimal(_)
        | ast::ExprKind::Boolean(_)
        | ast::ExprKind::Text(_)
        | ast::ExprKind::EnumValue { .. }
        | ast::ExprKind::None => false,
    }
}

fn type_is_json_encodable(ty: &Type) -> bool {
    match ty {
        Type::Integer | Type::Decimal | Type::Boolean | Type::Text => true,
        Type::List(item) => type_is_json_encodable(item),
        Type::Map(key, value) => key.as_ref() == &Type::Text && type_is_json_encodable(value),
        Type::Function(_, _)
        | Type::Pair(_, _)
        | Type::Task(_)
        | Type::Named(_)
        | Type::Applied(_, _)
        | Type::TypeParam(_)
        | Type::Optional(_)
        | Type::Result(_, _)
        | Type::Nothing => false,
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

function safeDivide
    visibility public
    parameter left as decimal
    parameter right as decimal
    returns result of decimal or text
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

function broken
    visibility private
    parameter value as integer
    parameter value as integer
    returns integer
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
                .any(|diag| diag.message.contains("duplicate parameter `value`") && diag.line == Some(7))
        );
    }

    #[test]
    fn reports_missing_return_when_not_all_paths_return() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.bad

function classify
    visibility private
    parameter value as integer
    returns text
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

    #[test]
    fn lowers_collection_updates_and_readback() {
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

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let function = &lowered.module.functions[0];
        let [
            Stmt::Let { .. },
            Stmt::Let { .. },
            Stmt::SetCollection { access: first_access, .. },
            Stmt::SetCollection { access: second_access, .. },
            Stmt::SetCollection { access: third_access, .. },
            Stmt::Return { value: Some(returned), .. },
        ] = &function.body.statements[..]
        else {
            panic!("expected collection updates followed by return");
        };

        assert_eq!(*first_access, crustacean_hir::CollectionAccessKind::AtIndex);
        assert_eq!(*second_access, crustacean_hir::CollectionAccessKind::ForKey);
        assert_eq!(*third_access, crustacean_hir::CollectionAccessKind::ForKey);
        assert!(matches!(returned.kind, ExprKind::Index { .. }));
    }

    #[test]
    fn lowers_async_wait_and_task_flow() {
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
    runs asynchronously
    parameter name as text
    returns integer
begin
    let pendingScore as task of integer = call fetchScore with name asynchronously
    let score as integer = wait for pendingScore
    return wait for call fetchScore with name
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let fetch_score = &lowered.module.functions[0];
        assert!(fetch_score.runs_asynchronously);

        let lookup_score = &lowered.module.functions[1];
        let [
            Stmt::Let {
                ty: pending_type,
                value: pending_value,
                ..
            },
            Stmt::Let {
                ty: score_type,
                value: score_value,
                ..
            },
            Stmt::Return {
                value: Some(returned),
                ..
            },
        ] = &lookup_score.body.statements[..]
        else {
            panic!("expected async let/let/return flow");
        };

        assert_eq!(*pending_type, Type::Task(Box::new(Type::Integer)));
        assert!(matches!(
            pending_value.kind,
            ExprKind::Call {
                asynchronously: true,
                ..
            }
        ));
        assert_eq!(*score_type, Type::Integer);
        assert!(matches!(score_value.kind, ExprKind::Wait { .. }));
        assert_eq!(returned.ty, Type::Integer);
        assert!(matches!(returned.kind, ExprKind::Wait { .. }));
    }

    #[test]
    fn reports_invalid_async_start_wait_and_direct_call_usage() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.async.invalid

function fetchScore
    visibility public
    runs asynchronously
    parameter name as text
    returns integer
begin
    return 10
end

function broken
    visibility private
    runs asynchronously
    parameter name as text
    returns integer
begin
    let pending = call fetchScore with name
    let wrongStart as task of integer = call name asynchronously
    return wait for 1
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(
            lowered
                .diagnostics
                .iter()
                .any(|diag| diag.message.contains("async function `fetchScore` must be used with `wait for call ...` or `call ... asynchronously`")),
            "{:?}",
            lowered.diagnostics
        );
        assert!(
            lowered
                .diagnostics
                .iter()
                .any(|diag| diag.message.contains("`call ... asynchronously` requires a function declared with `runs asynchronously`")),
            "{:?}",
            lowered.diagnostics
        );
        assert!(
            lowered
                .diagnostics
                .iter()
                .any(|diag| diag.message.contains("`wait for` requires `task of T`")),
            "{:?}",
            lowered.diagnostics
        );
    }

    #[test]
    fn lowers_function_types_and_callback_calls() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.function_values

export define reducer as alias of function taking integer and integer returning integer

function add
    visibility public
    parameter left as integer
    parameter right as integer
    returns integer
begin
    return left + right
end

function apply
    visibility public
    parameter op as function taking integer and integer returning integer
    returns integer
begin
    return call op with 1, 2
end

function choose
    visibility public
    returns function taking integer and integer returning integer
begin
    return add
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        assert_eq!(
            lowered.module.aliases[0].target,
            Type::Function(vec![Type::Integer, Type::Integer], Box::new(Type::Integer))
        );

        let apply = &lowered.module.functions[1];
        assert_eq!(
            apply.parameters[0].ty,
            Type::Function(vec![Type::Integer, Type::Integer], Box::new(Type::Integer))
        );
        let [Stmt::Return { value: Some(expr), .. }] = &apply.body.statements[..] else {
            panic!("expected callback return");
        };
        assert_eq!(expr.ty, Type::Integer);
        assert!(matches!(expr.kind, ExprKind::Call { .. }));

        let choose = &lowered.module.functions[2];
        let [Stmt::Return { value: Some(returned), .. }] = &choose.body.statements[..] else {
            panic!("expected function return");
        };
        assert_eq!(
            returned.ty,
            Type::Function(vec![Type::Integer, Type::Integer], Box::new(Type::Integer))
        );
    }

    #[test]
    fn lowers_lambda_expressions_with_closure_capture() {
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

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let make_adder = &lowered.module.functions[0];
        let [Stmt::Return { value: Some(returned), .. }] = &make_adder.body.statements[..] else {
            panic!("expected lambda return");
        };
        assert_eq!(
            returned.ty,
            Type::Function(vec![Type::Integer], Box::new(Type::Integer))
        );
        let ExprKind::Lambda {
            parameters,
            return_type,
            body,
        } = &returned.kind
        else {
            panic!("expected lowered lambda");
        };
        assert_eq!(parameters.len(), 1);
        assert_eq!(*return_type, Type::Integer);
        assert!(matches!(body.kind, ExprKind::Binary { .. }));
    }

    #[test]
    fn lowers_literal_and_wildcard_match_patterns() {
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

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let function = &lowered.module.functions[0];
        let [Stmt::Match { arms, .. }] = &function.body.statements[..] else {
            panic!("expected match statement");
        };
        assert!(matches!(arms[0].pattern.kind, crustacean_hir::MatchPatternKind::Boolean(true)));
        assert!(matches!(arms[1].pattern.kind, crustacean_hir::MatchPatternKind::Wildcard));
    }

    #[test]
    fn lowers_pair_types_literals_and_member_access() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.pairs

function describe
    visibility public
    returns text
begin
    let info as pair of integer and text = pair
    begin
        first 1
        second "ada"
    end
    return info.second
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let function = &lowered.module.functions[0];
        let [
            Stmt::Let { ty, value, .. },
            Stmt::Return {
                value: Some(returned),
                ..
            },
        ] = &function.body.statements[..]
        else {
            panic!("expected let and return");
        };
        assert_eq!(
            *ty,
            Type::Pair(Box::new(Type::Integer), Box::new(Type::Text))
        );
        assert!(matches!(value.kind, ExprKind::Pair { .. }));
        assert_eq!(returned.ty, Type::Text);
        assert!(matches!(returned.kind, ExprKind::Member { .. }));
    }

    #[test]
    fn lowers_expanded_stdlib_helpers() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.stdlib

function summarize
    visibility public
    returns text
begin
    let clean as text = call trim with " Ada "
    let loud as text = call uppercase with clean
    let quiet as text = call lowercase with loud
    let pieces as list of text = call split with "Ada,Lovelace", ","
    let normalized as text = call replaceAll with quiet, "ada", "grace"
    let hasPrefix as boolean = call startsWith with clean, "A"
    let values as list of integer = list
    begin
        value -1
        value 2
        value 4
    end
    let positive as list of integer = call filter with values, function
        parameter value as integer
        returns boolean
    begin
        value > 0
    end
    let texts as list of text = call transform with positive, function
        parameter value as integer
        returns text
    begin
        call toText with value
    end
    let finalTexts as list of text = call append with texts, normalized
    let joined as text = call join with finalTexts, ","
    let best as integer = call maximum with (call absolute with -4), (call minimum with 3, 5)
    if hasPrefix then
        let outputParts as list of text = call append with pieces, joined
        return call join with outputParts, "|"
    else
        return call toText with best
    end
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let function = &lowered.module.functions[0];
        let [
            Stmt::Let { ty: clean_ty, .. },
            Stmt::Let { ty: loud_ty, .. },
            Stmt::Let { ty: quiet_ty, .. },
            Stmt::Let { ty: pieces_ty, .. },
            Stmt::Let { ty: normalized_ty, .. },
            Stmt::Let { ty: prefix_ty, .. },
            Stmt::Let { ty: values_ty, .. },
            Stmt::Let { ty: positive_ty, .. },
            Stmt::Let { ty: texts_ty, .. },
            Stmt::Let { ty: final_texts_ty, .. },
            Stmt::Let { ty: joined_ty, .. },
            Stmt::Let { ty: best_ty, .. },
            Stmt::If { .. },
        ] = &function.body.statements[..]
        else {
            panic!("expected stdlib lowering flow");
        };
        assert_eq!(*clean_ty, Type::Text);
        assert_eq!(*loud_ty, Type::Text);
        assert_eq!(*quiet_ty, Type::Text);
        assert_eq!(*pieces_ty, Type::List(Box::new(Type::Text)));
        assert_eq!(*normalized_ty, Type::Text);
        assert_eq!(*prefix_ty, Type::Boolean);
        assert_eq!(*values_ty, Type::List(Box::new(Type::Integer)));
        assert_eq!(*positive_ty, Type::List(Box::new(Type::Integer)));
        assert_eq!(*texts_ty, Type::List(Box::new(Type::Text)));
        assert_eq!(*final_texts_ty, Type::List(Box::new(Type::Text)));
        assert_eq!(*joined_ty, Type::Text);
        assert_eq!(*best_ty, Type::Integer);
    }

    #[test]
    fn lowers_time_helpers() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.time

function issuedAtLabel
    visibility public
    returns text
begin
    let seconds as integer = call currentUnixSeconds
    let milliseconds as integer = call currentUnixMilliseconds
    return call toText with milliseconds
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let function = &lowered.module.functions[0];
        let [
            Stmt::Let { ty: seconds_ty, .. },
            Stmt::Let {
                ty: milliseconds_ty,
                ..
            },
            Stmt::Return {
                value: Some(returned),
                ..
            },
        ] = &function.body.statements[..]
        else {
            panic!("expected time helper lowering flow");
        };

        assert_eq!(*seconds_ty, Type::Integer);
        assert_eq!(*milliseconds_ty, Type::Integer);
        assert_eq!(returned.ty, Type::Text);
    }

    #[test]
    fn lowers_json_helpers() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.json

function serialize
    visibility public
    returns text
begin
    let payload as map of text to list of integer = map
    begin
        key "numbers" value list
        begin
            value 1
            value 2
        end
    end
    return call toJson with payload
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let function = &lowered.module.functions[0];
        let [
            Stmt::Let { ty: payload_ty, .. },
            Stmt::Return {
                value: Some(returned),
                ..
            },
        ] = &function.body.statements[..]
        else {
            panic!("expected json helper lowering flow");
        };

        assert_eq!(
            *payload_ty,
            Type::Map(Box::new(Type::Text), Box::new(Type::List(Box::new(Type::Integer))))
        );
        assert_eq!(returned.ty, Type::Text);
        assert!(matches!(
            returned.kind,
            ExprKind::BuiltinCall {
                kind: BuiltinCallKind::ToJson,
                ..
            }
        ));
    }

    #[test]
    fn lowers_http_capability_helpers() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.http

function fetch
    visibility public
    parameter client as httpClient
    returns result of httpResponse or text
begin
    let request as httpRequest = (httpRequest with
        method = "GET"
        path = "/users"
        headers = map
        begin
        end
        body = ""
    )
    return call sendHttp with client, request
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let function = &lowered.module.functions[0];
        assert_eq!(function.parameters[0].ty, Type::Named(String::from("httpClient")));
        assert_eq!(
            function.return_type,
            Type::Result(
                Box::new(Type::Named(String::from("httpResponse"))),
                Box::new(Type::Text),
            )
        );
        let [
            Stmt::Let { ty: request_ty, .. },
            Stmt::Return {
                value: Some(returned),
                ..
            },
        ] = &function.body.statements[..]
        else {
            panic!("expected http helper lowering flow");
        };

        assert_eq!(*request_ty, Type::Named(String::from("httpRequest")));
        assert!(matches!(
            returned.kind,
            ExprKind::BuiltinCall {
                kind: BuiltinCallKind::SendHttp,
                ..
            }
        ));
    }

    #[test]
    fn lowers_file_capability_helpers() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.files

function readConfig
    visibility public
    parameter files as fileSystem
    returns result of text or text
begin
    return call readTextFile with files, "config.txt"
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let function = &lowered.module.functions[0];
        assert_eq!(function.parameters[0].ty, Type::Named(String::from("fileSystem")));
        assert_eq!(
            function.return_type,
            Type::Result(Box::new(Type::Text), Box::new(Type::Text))
        );
        let [Stmt::Return {
            value: Some(returned),
            ..
        }] = &function.body.statements[..]
        else {
            panic!("expected file helper return flow");
        };

        assert!(matches!(
            returned.kind,
            ExprKind::BuiltinCall {
                kind: BuiltinCallKind::ReadTextFile,
                ..
            }
        ));
    }

    #[test]
    fn reports_json_helper_type_violations() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.json.invalid

function serialize
    visibility public
    parameter value as map of integer to text
    returns text
begin
    return call toJson with value
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(
            lowered
                .diagnostics
                .iter()
                .any(|diag| diag
                    .message
                    .contains("`toJson` requires a JSON-compatible value")),
            "{:?}",
            lowered.diagnostics
        );
    }

    #[test]
    fn reports_http_helper_effect_and_type_violations() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.http.invalid

function badPure
    visibility public
    effects pure
    parameter client as httpClient
    returns result of httpResponse or text
begin
    let request as httpRequest = (httpRequest with
        method = "GET"
        path = "/"
        headers = map
        begin
        end
        body = ""
    )
    return call sendHttp with client, request
end

function badTypes
    visibility public
    parameter client as text
    returns result of httpResponse or text
begin
    return call sendHttp with client, "nope"
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(
            lowered
                .diagnostics
                .iter()
                .any(|diag| diag
                    .message
                    .contains("`sendHttp` is not allowed inside functions declared with `effects pure`")),
            "{:?}",
            lowered.diagnostics
        );
        assert!(
            lowered
                .diagnostics
                .iter()
                .any(|diag| diag
                    .message
                    .contains("`sendHttp` requires `httpClient` as the first argument")),
            "{:?}",
            lowered.diagnostics
        );
        assert!(
            lowered
                .diagnostics
                .iter()
                .any(|diag| diag
                    .message
                    .contains("`sendHttp` requires `httpRequest` as the second argument")),
            "{:?}",
            lowered.diagnostics
        );
    }

    #[test]
    fn reports_file_helper_effect_and_type_violations() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.files.invalid

function badPure
    visibility public
    effects pure
    parameter files as fileSystem
    returns result of text or text
begin
    return call readTextFile with files, "config.txt"
end

function badTypes
    visibility public
    parameter files as text
    returns result of text or text
begin
    return call readTextFile with files, 1
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(
            lowered
                .diagnostics
                .iter()
                .any(|diag| diag
                    .message
                    .contains("`readTextFile` is not allowed inside functions declared with `effects pure`")),
            "{:?}",
            lowered.diagnostics
        );
        assert!(
            lowered
                .diagnostics
                .iter()
                .any(|diag| diag
                    .message
                    .contains("`readTextFile` requires `fileSystem` as the first argument")),
            "{:?}",
            lowered.diagnostics
        );
        assert!(
            lowered
                .diagnostics
                .iter()
                .any(|diag| diag
                    .message
                    .contains("`readTextFile` requires `text` path as the second argument")),
            "{:?}",
            lowered.diagnostics
        );
    }

    #[test]
    fn reports_pure_function_effect_violations() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.effects

function unsafeLookup
    visibility private
    parameter items as list of integer
    returns integer
begin
    return value in items at index 0
end

function compute
    visibility public
    effects pure
    parameter items as list of integer
    returns integer
begin
    return call unsafeLookup with items
end

function brokenAsync
    visibility private
    effects pure
    runs asynchronously
    returns integer
begin
    return 1
end

function readClock
    visibility public
    effects pure
    returns integer
begin
    return call currentUnixSeconds
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(
            lowered
                .diagnostics
                .iter()
                .any(|diag| diag
                    .message
                    .contains("pure functions may only call functions declared with `effects pure`")),
            "{:?}",
            lowered.diagnostics
        );
        assert!(
            lowered
                .diagnostics
                .iter()
                .any(|diag| diag
                    .message
                    .contains("function cannot declare both `effects pure` and `runs asynchronously`")),
            "{:?}",
            lowered.diagnostics
        );
        assert!(
            lowered
                .diagnostics
                .iter()
                .any(|diag| diag
                    .message
                    .contains("`currentUnixSeconds` is not allowed inside functions declared with `effects pure`")),
            "{:?}",
            lowered.diagnostics
        );
    }

    #[test]
    fn reports_wait_for_used_outside_async_function() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.async.invalid_wait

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
    return wait for call fetchScore with name
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

        let lowered = lower_program(&parsed.program);
        assert!(
            lowered
                .diagnostics
                .iter()
                .any(|diag| diag.message.contains("`wait for` is only allowed inside functions marked `runs asynchronously`")),
            "{:?}",
            lowered.diagnostics
        );
    }
}
