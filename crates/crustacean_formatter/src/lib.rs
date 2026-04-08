use crustacean_ast::{
    BinaryOp, Block, CollectionAccessKind, Decl, Expr, ExprKind, MapEntryExpr, MatchArm,
    MatchPattern, MatchPatternKind, PrimitiveType, Program, QualifiedName, RecordFieldValue, Stmt,
    TypeExpr, TypeExprKind, UnaryOp,
};

pub fn format_program(program: &Program) -> String {
    let mut lines = Vec::new();

    if let Some(module) = &program.module {
        lines.push(format!("module {}", format_qualified_name(module)));
    }

    if !program.uses.is_empty() {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        for use_decl in &program.uses {
            let mut line = format!("use {}", format_qualified_name(&use_decl.path));
            if let Some(alias) = &use_decl.alias {
                line.push_str(&format!(" as {alias}"));
            }
            if !use_decl.exposing.is_empty() {
                line.push_str(&format!(" exposing {}", use_decl.exposing.join(", ")));
            }
            lines.push(line);
        }
    }

    if !program.declarations.is_empty() {
        if !lines.is_empty() {
            lines.push(String::new());
        }

        for (index, declaration) in program.declarations.iter().enumerate() {
            if index > 0 {
                lines.push(String::new());
            }
            lines.extend(format_decl(declaration));
        }
    }

    format!("{}\n", lines.join("\n"))
}

fn format_decl(decl: &Decl) -> Vec<String> {
    match decl {
        Decl::Record(record) => {
            let mut lines = vec![format!(
                "{}define {}{} as record with",
                if record.exported { "export " } else { "" },
                record.name,
                format_type_params(&record.type_params)
            )];
            for field in &record.fields {
                lines.push(format!("    {} as {}", field.name, format_type(&field.ty)));
            }
            lines.push(String::from("end"));
            lines
        }
        Decl::Enum(enm) => {
            let mut lines = vec![format!(
                "{}define {}{} as enum with",
                if enm.exported { "export " } else { "" },
                enm.name,
                format_type_params(&enm.type_params)
            )];
            for variant in &enm.variants {
                let mut line = format!("    {}", variant.name);
                if let Some(payload) = &variant.payload_type {
                    line.push_str(&format!(" {}", format_type(payload)));
                }
                lines.push(line);
            }
            lines.push(String::from("end"));
            lines
        }
        Decl::Alias(alias) => vec![format!(
            "{}define {}{} as alias of {}",
            if alias.exported { "export " } else { "" },
            alias.name,
            format_type_params(&alias.type_params),
            format_type(&alias.target)
        )],
        Decl::Function(function) => {
            let mut lines = vec![format!(
                "function {}{}",
                function.name,
                format_type_params(&function.type_params)
            )];
            lines.push(format!(
                "    visibility {}",
                if function.exported { "public" } else { "private" }
            ));
            if function.is_pure {
                lines.push(String::from("    effects pure"));
            }
            if function.runs_asynchronously {
                lines.push(String::from("    runs asynchronously"));
            }
            if let Some(binding) = &function.external_binding {
                lines.push(format!(
                    "    external binding {}",
                    format_qualified_name(&binding.path)
                ));
            }
            for parameter in &function.parameters {
                lines.push(format!(
                    "    parameter {} as {}",
                    parameter.name,
                    format_type(&parameter.ty)
                ));
            }
            lines.push(format!("    returns {}", format_type(&function.return_type)));
            if function.external_binding.is_some() {
                lines.push(String::from("end"));
                return lines;
            }
            lines.push(String::from("begin"));
            lines.extend(format_block(&function.body, 1));
            lines.push(String::from("end"));
            lines
        }
    }
}

fn format_block(block: &Block, depth: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for statement in &block.statements {
        lines.extend(format_stmt(statement, depth));
    }
    lines
}

fn format_stmt(stmt: &Stmt, depth: usize) -> Vec<String> {
    let indent = "    ".repeat(depth);
    match stmt {
        Stmt::Let {
            name,
            mutable,
            ty,
            value,
            ..
        } => vec![format!(
            "{indent}let {}{}{} = {}",
            if *mutable { "mutable " } else { "" },
            name,
            ty.as_ref()
                .map(|ty| format!(" as {}", format_type(ty)))
                .unwrap_or_default(),
            format_expr_at_depth(value, depth)
        )],
        Stmt::Set { name, value, .. } => {
            vec![format!("{indent}set {name} = {}", format_expr_at_depth(value, depth))]
        }
        Stmt::SetCollection {
            collection,
            access,
            index,
            value,
            ..
        } => {
            let target = match access {
                CollectionAccessKind::AtIndex => format!(
                    "value in {} at index {}",
                    format_expr_at_depth(collection, depth),
                    format_expr_at_depth(index, depth)
                ),
                CollectionAccessKind::ForKey => format!(
                    "value in {} for key {}",
                    format_expr_at_depth(collection, depth),
                    format_expr_at_depth(index, depth)
                ),
                CollectionAccessKind::Unknown => format!(
                    "value in {} at index {}",
                    format_expr_at_depth(collection, depth),
                    format_expr_at_depth(index, depth)
                ),
            };
            vec![format!(
                "{indent}set {target} to {}",
                format_expr_at_depth(value, depth)
            )]
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            let mut lines = vec![format!("{indent}if {} then", format_expr_at_depth(condition, depth))];
            lines.extend(format_block(then_block, depth + 1));
            if let Some(else_block) = else_block {
                lines.push(format!("{indent}else"));
                lines.extend(format_block(else_block, depth + 1));
            }
            lines.push(format!("{indent}end"));
            lines
        }
        Stmt::While { condition, body, .. } => {
            let mut lines = vec![format!("{indent}while {} do", format_expr_at_depth(condition, depth))];
            lines.extend(format_block(body, depth + 1));
            lines.push(format!("{indent}end"));
            lines
        }
        Stmt::ForEach {
            item_name,
            iterable,
            body,
            ..
        } => {
            let mut lines = vec![format!(
                "{indent}for each {item_name} in {} do",
                format_expr_at_depth(iterable, depth)
            )];
            lines.extend(format_block(body, depth + 1));
            lines.push(format!("{indent}end"));
            lines
        }
        Stmt::Return { value, .. } => match value {
            Some(value) => vec![format!("{indent}return {}", format_expr_at_depth(value, depth))],
            None => vec![format!("{indent}return")],
        },
        Stmt::Match { subject, arms, .. } => {
            let mut lines = vec![format!("{indent}match {}", format_expr_at_depth(subject, depth))];
            for arm in arms {
                lines.extend(format_match_arm(arm, depth + 1));
            }
            lines.push(format!("{indent}end"));
            lines
        }
        Stmt::Expr { expr, .. } => vec![format!("{indent}{}", format_expr_at_depth(expr, depth))],
    }
}

fn format_type(ty: &TypeExpr) -> String {
    match &ty.kind {
        TypeExprKind::Primitive(primitive) => match primitive {
            PrimitiveType::Integer => String::from("integer"),
            PrimitiveType::Decimal => String::from("decimal"),
            PrimitiveType::Boolean => String::from("boolean"),
            PrimitiveType::Text => String::from("text"),
            PrimitiveType::Nothing => String::from("nothing"),
        },
        TypeExprKind::Named { name, arguments } => {
            if arguments.is_empty() {
                format_qualified_name(name)
            } else {
                format!(
                    "{} of {}",
                    format_qualified_name(name),
                    arguments
                        .iter()
                        .map(format_type)
                        .collect::<Vec<_>>()
                        .join(" and ")
                )
            }
        }
        TypeExprKind::Function {
            parameters,
            return_type,
        } => {
            if parameters.is_empty() {
                format!("function returning {}", format_type(return_type))
            } else {
                format!(
                    "function taking {} returning {}",
                    parameters
                        .iter()
                        .map(format_type)
                        .collect::<Vec<_>>()
                        .join(" and "),
                    format_type(return_type)
                )
            }
        }
        TypeExprKind::Pair(first, second) => {
            format!("pair of {} and {}", format_type(first), format_type(second))
        }
        TypeExprKind::Task(inner) => format!("task of {}", format_type(inner)),
        TypeExprKind::List(item) => format!("list of {}", format_type(item)),
        TypeExprKind::Map(key, value) => {
            format!("map of {} to {}", format_type(key), format_type(value))
        }
        TypeExprKind::Optional(inner) => format!("optional {}", format_type(inner)),
        TypeExprKind::Result(ok, error) => {
            format!("result of {} or {}", format_type(ok), format_type(error))
        }
    }
}

fn format_expr_at_depth(expr: &Expr, depth: usize) -> String {
    match &expr.kind {
        ExprKind::Integer(value) => value.to_string(),
        ExprKind::Decimal(value) => value.clone(),
        ExprKind::Boolean(value) => value.to_string(),
        ExprKind::Text(value) => format!("{value:?}"),
        ExprKind::Name(name) => name.clone(),
        ExprKind::List(items) => format_list_expr(items, depth),
        ExprKind::Map(entries) => format_map_expr(entries, depth),
        ExprKind::Pair { first, second } => format_pair_expr(first, second, depth),
        ExprKind::Lambda {
            parameters,
            return_type,
            body,
        } => {
            let indent = "    ".repeat(depth + 1);
            let mut out = String::from("function\n");
            for parameter in parameters {
                out.push_str(&format!(
                    "{indent}parameter {} as {}\n",
                    parameter.name,
                    format_type(&parameter.ty)
                ));
            }
            out.push_str(&format!(
                "{indent}returns {}\n",
                format_type(return_type)
            ));
            out.push_str(&format!(
                "{}begin\n",
                "    ".repeat(depth)
            ));
            out.push_str(&format!(
                "{indent}{}\n",
                format_expr_at_depth(body, depth + 1)
            ));
            out.push_str(&format!("{}end", "    ".repeat(depth)));
            out
        }
        ExprKind::Call {
            callee,
            arguments,
            asynchronously,
        } => {
            let mut out = format!("call {}", format_expr_at_depth(callee, depth));
            if !arguments.is_empty() {
                out.push_str(&format!(
                    " with {}",
                    arguments
                        .iter()
                        .map(|argument| format_expr_at_depth(argument, depth))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            if *asynchronously {
                out.push_str(" asynchronously");
            }
            out
        }
        ExprKind::Wait { expr } => format!("wait for {}", format_expr_at_depth(expr, depth)),
        ExprKind::Member { base, member } => {
            format!("{}.{}", format_expr_at_depth(base, depth), member)
        }
        ExprKind::Index {
            base,
            index,
            access,
        } => match access {
            CollectionAccessKind::AtIndex => format!(
                "value in {} at index {}",
                format_expr_at_depth(base, depth),
                format_expr_at_depth(index, depth)
            ),
            CollectionAccessKind::ForKey => format!(
                "value in {} for key {}",
                format_expr_at_depth(base, depth),
                format_expr_at_depth(index, depth)
            ),
            CollectionAccessKind::Unknown => format!(
                "{}[{}]",
                format_expr_at_depth(base, depth),
                format_expr_at_depth(index, depth)
            ),
        },
        ExprKind::Unary { op, expr } => match op {
            UnaryOp::Negate => format!("-{}", format_expr_at_depth(expr, depth)),
            UnaryOp::Not => format!("not {}", format_expr_at_depth(expr, depth)),
        },
        ExprKind::Binary { op, left, right } => format!(
            "({} {} {})",
            format_expr_at_depth(left, depth),
            format_binary_op(op),
            format_expr_at_depth(right, depth)
        ),
        ExprKind::RecordLiteral {
            type_name,
            type_arguments,
            fields,
        } => format_record_expr(type_name, type_arguments, fields, depth),
        ExprKind::EnumValue {
            enum_name,
            type_arguments,
            variant_name,
            payload,
        } => {
            let mut out = if type_arguments.is_empty() {
                format!("{enum_name}.{variant_name}")
            } else {
                format!(
                    "{} of {}.{}",
                    enum_name,
                    type_arguments
                        .iter()
                        .map(format_type)
                        .collect::<Vec<_>>()
                        .join(" and "),
                    variant_name
                )
            };
            if let Some(payload) = payload {
                out.push(' ');
                out.push_str(&format_expr_at_depth(payload, depth));
            }
            out
        }
        ExprKind::Some(value) => format!("some {}", format_expr_at_depth(value, depth)),
        ExprKind::None => String::from("none"),
        ExprKind::Ok(value) => format!("ok {}", format_expr_at_depth(value, depth)),
        ExprKind::Error(value) => format!("error {}", format_expr_at_depth(value, depth)),
    }
}

fn format_record_expr(
    type_name: &str,
    type_arguments: &[TypeExpr],
    fields: &[RecordFieldValue],
    depth: usize,
) -> String {
    if fields.is_empty() {
        return format!(
            "{}{} with",
            type_name,
            if type_arguments.is_empty() {
                String::new()
            } else {
                format!(
                    " of {}",
                    type_arguments
                        .iter()
                        .map(format_type)
                        .collect::<Vec<_>>()
                        .join(" and ")
                )
            }
        );
    }

    let indent = "    ".repeat(depth + 1);
    let mut out = format!(
        "{}{} with\n",
        type_name,
        if type_arguments.is_empty() {
            String::new()
        } else {
            format!(
                " of {}",
                type_arguments
                    .iter()
                    .map(format_type)
                    .collect::<Vec<_>>()
                    .join(" and ")
            )
        }
    );
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        out.push_str(&format!(
            "{}{} = {}",
            indent,
            field.name,
            format_expr_at_depth(&field.value, depth + 1)
        ));
    }
    out
}

fn format_list_expr(items: &[Expr], depth: usize) -> String {
    let indent = "    ".repeat(depth);
    let entry_indent = "    ".repeat(depth + 1);
    let mut out = String::from("list\n");
    out.push_str(&format!("{indent}begin"));
    for item in items {
        out.push('\n');
        out.push_str(&format!(
            "{}value {}",
            entry_indent,
            format_expr_at_depth(item, depth + 1)
        ));
    }
    out.push('\n');
    out.push_str(&format!("{indent}end"));
    out
}

fn format_map_expr(entries: &[MapEntryExpr], depth: usize) -> String {
    let indent = "    ".repeat(depth);
    let entry_indent = "    ".repeat(depth + 1);
    let mut out = String::from("map\n");
    out.push_str(&format!("{indent}begin"));
    for (index, entry) in entries.iter().enumerate() {
        let _ = index;
        out.push('\n');
        out.push_str(&format!(
            "{}key {} value {}",
            entry_indent,
            format_expr_at_depth(&entry.key, depth + 1),
            format_expr_at_depth(&entry.value, depth + 1)
        ));
    }
    out.push('\n');
    out.push_str(&format!("{indent}end"));
    out
}

fn format_pair_expr(first: &Expr, second: &Expr, depth: usize) -> String {
    let indent = "    ".repeat(depth);
    let entry_indent = "    ".repeat(depth + 1);
    let mut out = String::from("pair\n");
    out.push_str(&format!("{indent}begin"));
    out.push('\n');
    out.push_str(&format!(
        "{}first {}",
        entry_indent,
        format_expr_at_depth(first, depth + 1)
    ));
    out.push('\n');
    out.push_str(&format!(
        "{}second {}",
        entry_indent,
        format_expr_at_depth(second, depth + 1)
    ));
    out.push('\n');
    out.push_str(&format!("{indent}end"));
    out
}

fn format_qualified_name(name: &QualifiedName) -> String {
    name.0.join(".")
}

fn format_type_params(type_params: &[String]) -> String {
    if type_params.is_empty() {
        String::new()
    } else {
        format!(" of {}", type_params.join(" and "))
    }
}

fn format_match_arm(arm: &MatchArm, depth: usize) -> Vec<String> {
    let indent = "    ".repeat(depth);
    let mut lines = vec![format!("{indent}when {} then", format_match_pattern(&arm.pattern))];
    lines.extend(format_block(&arm.body, depth + 1));
    lines
}

fn format_match_pattern(pattern: &MatchPattern) -> String {
    match &pattern.kind {
        MatchPatternKind::Wildcard => String::from("any"),
        MatchPatternKind::Integer(value) => value.to_string(),
        MatchPatternKind::Decimal(value) => value.clone(),
        MatchPatternKind::Boolean(value) => value.to_string(),
        MatchPatternKind::Text(value) => format!("{value:?}"),
        MatchPatternKind::Some(binding) => binding
            .as_ref()
            .map(|binding| format!("some {binding}"))
            .unwrap_or_else(|| String::from("some")),
        MatchPatternKind::None => String::from("none"),
        MatchPatternKind::Ok(binding) => binding
            .as_ref()
            .map(|binding| format!("ok {binding}"))
            .unwrap_or_else(|| String::from("ok")),
        MatchPatternKind::Error(binding) => binding
            .as_ref()
            .map(|binding| format!("error {binding}"))
            .unwrap_or_else(|| String::from("error")),
        MatchPatternKind::Variant {
            variant_name,
            binding,
        } => binding
            .as_ref()
            .map(|binding| format!("{variant_name} {binding}"))
            .unwrap_or_else(|| variant_name.clone()),
    }
}

fn format_binary_op(op: &BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add => "+",
        BinaryOp::Subtract => "-",
        BinaryOp::Multiply => "*",
        BinaryOp::Divide => "/",
        BinaryOp::Equal => "==",
        BinaryOp::NotEqual => "!=",
        BinaryOp::LessThan => "<",
        BinaryOp::LessThanOrEqual => "<=",
        BinaryOp::GreaterThan => ">",
        BinaryOp::GreaterThanOrEqual => ">=",
        BinaryOp::And => "and",
        BinaryOp::Or => "or",
    }
}

#[cfg(test)]
mod tests {
    use super::format_program;
    use crustacean_parser::parse_source;
    use crustacean_source::SourceFile;

    #[test]
    fn formats_collections_program() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.collections

function lookupScore
    visibility public
    runs asynchronously
    parameter name as text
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

    if name == "numbers" then
        return value in numbers at index 1
    end

    return value in scores for key name
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let formatted = format_program(&parsed.program);
        assert!(formatted.contains("function lookupScore"));
        assert!(formatted.contains("visibility public"));
        assert!(formatted.contains("parameter name as text"));
        assert!(formatted.contains("let numbers as list of integer = list\n    begin\n        value 1\n        value 2\n        value 3\n    end"));
        assert!(formatted.contains("let scores as map of text to integer = map\n    begin\n        key \"ada\" value 10\n        key \"grace\" value 9\n    end"));
        assert!(formatted.contains("set value in numbers at index 1 to 99"));
        assert!(formatted.contains("set value in scores for key \"ada\" to 11"));
        assert!(formatted.contains("return value in scores for key name"));
    }

    #[test]
    fn formats_v0_2_alias_and_inferred_let() {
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

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let formatted = format_program(&parsed.program);
        assert!(formatted.contains("use examples.math as math"));
        assert!(formatted.contains("define scoreMap as alias of map of text to integer"));
        assert!(formatted.contains("function displayScore"));
        assert!(formatted.contains("visibility private"));
        assert!(formatted.contains("parameter scores as scoreMap"));
        assert!(formatted.contains("let maybeScore = call get with scores, name"));
        assert!(formatted.contains("return call valueOr with maybeScore, 0"));
    }

    #[test]
    fn formats_v0_3_generics_and_match() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.v0_3

use app.math exposing add,subtract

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
        let formatted = format_program(&parsed.program);
        assert!(formatted.contains("use app.math exposing add, subtract"));
        assert!(formatted.contains("function first of T"));
        assert!(formatted.contains("visibility private"));
        assert!(formatted.contains("parameter items as list of T"));
        assert!(formatted.contains("returns optional T"));
        assert!(formatted.contains("when success userId then"));
        assert!(formatted.contains("return call get with items, 0"));
    }

    #[test]
    fn formats_async_controlled_english_surface() {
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
    let score as integer = wait for pendingScore
    return score
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let formatted = format_program(&parsed.program);
        assert!(formatted.contains("runs asynchronously"));
        assert!(formatted.contains("function lookupScore"));
        assert!(formatted.contains("let pendingScore as task of integer = call fetchScore with name asynchronously"));
        assert!(formatted.contains("let score as integer = wait for pendingScore"));
    }

    #[test]
    fn formats_pure_function_clause() {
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

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let formatted = format_program(&parsed.program);
        assert!(formatted.contains("effects pure"));
        assert!(formatted.contains("return call trim with name"));
    }

    #[test]
    fn formats_function_types_canonically() {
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

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let formatted = format_program(&parsed.program);
        assert!(formatted.contains("define reducer as alias of function taking integer and integer returning integer"));
        assert!(formatted.contains("parameter op as function taking integer and integer returning integer"));
    }

    #[test]
    fn formats_lambda_surface_canonically() {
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
        let formatted = format_program(&parsed.program);
        assert!(formatted.contains("returns function taking integer returning integer"));
        assert!(formatted.contains("return function"));
        assert!(formatted.contains("parameter value as integer"));
    }

    #[test]
    fn formats_literal_and_wildcard_match_patterns() {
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
        let formatted = format_program(&parsed.program);
        assert!(formatted.contains("when true then"));
        assert!(formatted.contains("when any then"));
    }

    #[test]
    fn formats_pair_surface_canonically() {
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

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let formatted = format_program(&parsed.program);
        assert!(formatted.contains("returns pair of integer and text"));
        assert!(formatted.contains("return pair"));
        assert!(formatted.contains("first 1"));
        assert!(formatted.contains("second \"ada\""));
    }

    #[test]
    fn formats_external_binding_function_canonically() {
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

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let formatted = format_program(&parsed.program);
        assert!(formatted.contains("external binding lodash.chunk"));
        assert!(!formatted.contains("begin"));
        assert!(formatted.contains("returns list of list of text\nend"));
    }
}
