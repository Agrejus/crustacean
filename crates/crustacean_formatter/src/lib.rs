use crustacean_ast::{
    BinaryOp, Block, Decl, Expr, ExprKind, MapEntryExpr, MatchArm, MatchPattern, MatchPatternKind,
    PrimitiveType, Program, QualifiedName, RecordFieldValue, Stmt, TypeExpr, TypeExprKind, UnaryOp,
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
                "{}define function {}{}",
                if function.exported { "export " } else { "" },
                function.name,
                format_type_params(&function.type_params)
            )];
            if let Some(first) = function.parameters.first() {
                lines.push(format!(
                    "    given {} as {}",
                    first.name,
                    format_type(&first.ty)
                ));
                for parameter in function.parameters.iter().skip(1) {
                    lines.push(format!(
                        "    and {} as {}",
                        parameter.name,
                        format_type(&parameter.ty)
                    ));
                }
            }
            lines.push(format!("    return {}", format_type(&function.return_type)));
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
            format_expr(value)
        )],
        Stmt::Set { name, value, .. } => {
            vec![format!("{indent}set {name} = {}", format_expr(value))]
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            let mut lines = vec![format!("{indent}if {} then", format_expr(condition))];
            lines.extend(format_block(then_block, depth + 1));
            if let Some(else_block) = else_block {
                lines.push(format!("{indent}else"));
                lines.extend(format_block(else_block, depth + 1));
            }
            lines.push(format!("{indent}end"));
            lines
        }
        Stmt::While { condition, body, .. } => {
            let mut lines = vec![format!("{indent}while {} do", format_expr(condition))];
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
                format_expr(iterable)
            )];
            lines.extend(format_block(body, depth + 1));
            lines.push(format!("{indent}end"));
            lines
        }
        Stmt::Return { value, .. } => match value {
            Some(value) => vec![format!("{indent}return {}", format_expr(value))],
            None => vec![format!("{indent}return")],
        },
        Stmt::Match { subject, arms, .. } => {
            let mut lines = vec![format!("{indent}match {}", format_expr(subject))];
            for arm in arms {
                lines.extend(format_match_arm(arm, depth + 1));
            }
            lines.push(format!("{indent}end"));
            lines
        }
        Stmt::Expr { expr, .. } => vec![format!("{indent}{}", format_expr(expr))],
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

fn format_expr(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::Integer(value) => value.to_string(),
        ExprKind::Decimal(value) => value.clone(),
        ExprKind::Boolean(value) => value.to_string(),
        ExprKind::Text(value) => format!("{value:?}"),
        ExprKind::Name(name) => name.clone(),
        ExprKind::List(items) => format!(
            "[{}]",
            items.iter().map(format_expr).collect::<Vec<_>>().join(", ")
        ),
        ExprKind::Map(entries) => format_map_expr(entries),
        ExprKind::Call { callee, arguments } => format!(
            "{}({})",
            format_expr(callee),
            arguments.iter().map(format_expr).collect::<Vec<_>>().join(", ")
        ),
        ExprKind::Member { base, member } => format!("{}.{}", format_expr(base), member),
        ExprKind::Index { base, index } => format!("{}[{}]", format_expr(base), format_expr(index)),
        ExprKind::Unary { op, expr } => match op {
            UnaryOp::Negate => format!("-{}", format_expr(expr)),
            UnaryOp::Not => format!("not {}", format_expr(expr)),
        },
        ExprKind::Binary { op, left, right } => format!(
            "({} {} {})",
            format_expr(left),
            format_binary_op(op),
            format_expr(right)
        ),
        ExprKind::RecordLiteral {
            type_name,
            type_arguments,
            fields,
        } => format_record_expr(type_name, type_arguments, fields),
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
                out.push_str(&format_expr(payload));
            }
            out
        }
        ExprKind::Some(value) => format!("some {}", format_expr(value)),
        ExprKind::None => String::from("none"),
        ExprKind::Ok(value) => format!("ok {}", format_expr(value)),
        ExprKind::Error(value) => format!("error {}", format_expr(value)),
    }
}

fn format_record_expr(type_name: &str, type_arguments: &[TypeExpr], fields: &[RecordFieldValue]) -> String {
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
        out.push_str(&format!("    {} = {}", field.name, format_expr(&field.value)));
    }
    out
}

fn format_map_expr(entries: &[MapEntryExpr]) -> String {
    if entries.is_empty() {
        return String::from("{}");
    }

    let mut out = String::from("{\n");
    for (index, entry) in entries.iter().enumerate() {
        if index > 0 {
            out.push_str(",\n");
        }
        out.push_str(&format!(
            "    {}: {}",
            format_expr(&entry.key),
            format_expr(&entry.value)
        ));
    }
    out.push_str("\n}");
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

export define function lookupScore
    given name as text
    return integer
begin
    let numbers as list of integer = [1, 2, 3]
    let scores as map of text to integer = {
        "ada": 10,
        "grace": 9
    }

    if name == "numbers" then
        return numbers[1]
    end

    return scores[name]
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let formatted = format_program(&parsed.program);
        assert!(formatted.contains("let scores as map of text to integer = {\n    \"ada\": 10,\n    \"grace\": 9\n}"));
        assert!(formatted.contains("return scores[name]"));
    }

    #[test]
    fn formats_v0_2_alias_and_inferred_let() {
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
    let maybeScore = get(scores,name)
    return valueOr(maybeScore,0)
end
"#,
        );

        let parsed = parse_source(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let formatted = format_program(&parsed.program);
        assert!(formatted.contains("use examples.math as math"));
        assert!(formatted.contains("define scoreMap as alias of map of text to integer"));
        assert!(formatted.contains("let maybeScore = get(scores, name)"));
        assert!(formatted.contains("return valueOr(maybeScore, 0)"));
    }

    #[test]
    fn formats_v0_3_generics_and_match() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.v0_3

use app.math exposing add,subtract

define function first of T
    given items as list of T
    return optional T
begin
    return get(items,0)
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
        let formatted = format_program(&parsed.program);
        assert!(formatted.contains("use app.math exposing add, subtract"));
        assert!(formatted.contains("define function first of T"));
        assert!(formatted.contains("when success userId then"));
        assert!(formatted.contains("return get(items, 0)"));
    }
}
