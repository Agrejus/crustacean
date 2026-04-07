use crustacean_hir as hir;
use crustacean_types::Type;

pub fn emit_module(module: &hir::Module) -> String {
    let mut sections = Vec::new();

    if let Some(name) = &module.name {
        sections.push(format!("# module {name}"));
    }

    let mut imports = Vec::new();
    if !module.records.is_empty() {
        imports.push("from dataclasses import dataclass".to_string());
    }
    if module.enums.iter().any(enum_is_plain) {
        imports.push("from enum import Enum".to_string());
    }
    if !imports.is_empty() {
        sections.push(imports.join("\n"));
    }

    let mut helpers = Vec::new();
    if module_uses_indexing(module) {
        helpers.push(
            "def crust_get_list(value, index):\n    if not isinstance(index, int) or index < 0 or index >= len(value):\n        raise IndexError(\"list index out of range\")\n    return value[index]".to_string(),
        );
        helpers.push(
            "def crust_get_map(value, key):\n    if key not in value:\n        raise KeyError(\"map key not found\")\n    return value[key]".to_string(),
        );
    }
    if module_uses_safe_get(module) {
        helpers.push(
            "def crust_get_list_optional(value, index):\n    if not isinstance(index, int) or index < 0 or index >= len(value):\n        return {\"kind\": \"none\"}\n    return {\"kind\": \"some\", \"value\": value[index]}".to_string(),
        );
        helpers.push(
            "def crust_get_map_optional(value, key):\n    if key not in value:\n        return {\"kind\": \"none\"}\n    return {\"kind\": \"some\", \"value\": value[key]}".to_string(),
        );
    }
    if !helpers.is_empty() {
        sections.push(helpers.join("\n\n"));
    }

    for record in &module.records {
        sections.push(emit_record(record).trim_end().to_string());
    }

    for enm in &module.enums {
        sections.push(emit_enum(enm).trim_end().to_string());
    }

    for function in &module.functions {
        sections.push(emit_function(function).trim_end().to_string());
    }

    sections.join("\n\n")
}

fn emit_record(record: &hir::RecordDecl) -> String {
    let mut out = String::from("@dataclass(frozen=True)\n");
    out.push_str(&format!("class {}:\n", record.name));
    if record.fields.is_empty() {
        out.push_str("    pass\n");
        return out;
    }

    for field in &record.fields {
        out.push_str(&format!("    {}: {}\n", field.name, emit_type(&field.ty)));
    }
    out
}

fn emit_enum(enm: &hir::EnumDecl) -> String {
    if !enum_is_plain(enm) {
        let mut out = format!("# tagged enum {}\n", enm.name);
        for variant in &enm.variants {
            match &variant.payload_type {
                Some(payload_type) => {
                    out.push_str(&format!(
                        "#   {} carries {}\n",
                        variant.name,
                        emit_type(payload_type)
                    ));
                }
                None => out.push_str(&format!("#   {}\n", variant.name)),
            }
        }
        return out;
    }

    let mut out = format!("class {}(Enum):\n", enm.name);
    for variant in &enm.variants {
        out.push_str(&format!("    {} = {:?}\n", variant.name, variant.name));
    }
    out
}

fn emit_function(function: &hir::FunctionDecl) -> String {
    let parameters = function
        .parameters
        .iter()
        .map(|param| param.name.clone())
        .collect::<Vec<_>>()
        .join(", ");

    let mut out = format!("def {}({parameters}):\n", function.name);
    if function.body.statements.is_empty() {
        out.push_str("    pass\n");
        return out;
    }

    out.push_str(&emit_block(&function.body, 1));
    out
}

fn emit_block(block: &hir::Block, depth: usize) -> String {
    let mut out = String::new();
    for statement in &block.statements {
        out.push_str(&emit_stmt(statement, depth));
    }
    out
}

fn emit_stmt(statement: &hir::Stmt, depth: usize) -> String {
    let indent = "    ".repeat(depth);
    match statement {
        hir::Stmt::Let { name, value, .. } => {
            format!("{indent}{name} = {}\n", emit_expr(value))
        }
        hir::Stmt::Set { name, value, .. } => {
            format!("{indent}{name} = {}\n", emit_expr(value))
        }
        hir::Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            let mut out = format!("{indent}if {}:\n", emit_expr(condition));
            out.push_str(&emit_nonempty_block(then_block, depth + 1));
            if let Some(else_block) = else_block {
                out.push_str(&format!("{indent}else:\n"));
                out.push_str(&emit_nonempty_block(else_block, depth + 1));
            }
            out
        }
        hir::Stmt::While { condition, body, .. } => {
            let mut out = format!("{indent}while {}:\n", emit_expr(condition));
            out.push_str(&emit_nonempty_block(body, depth + 1));
            out
        }
        hir::Stmt::ForEach {
            item_name,
            iterable,
            body,
            ..
        } => {
            let mut out = format!("{indent}for {item_name} in {}:\n", emit_expr(iterable));
            out.push_str(&emit_nonempty_block(body, depth + 1));
            out
        }
        hir::Stmt::Return { value, .. } => match value {
            Some(value) => format!("{indent}return {}\n", emit_expr(value)),
            None => format!("{indent}return\n"),
        },
        hir::Stmt::Match { subject, arms, .. } => emit_match_stmt(subject, arms, depth),
        hir::Stmt::Expr { expr, .. } => format!("{indent}{}\n", emit_expr(expr)),
    }
}

fn emit_nonempty_block(block: &hir::Block, depth: usize) -> String {
    if block.statements.is_empty() {
        return format!("{}pass\n", "    ".repeat(depth));
    }
    emit_block(block, depth)
}

fn emit_expr(expr: &hir::Expr) -> String {
    match &expr.kind {
        hir::ExprKind::Integer(value) => value.to_string(),
        hir::ExprKind::Decimal(value) => value.clone(),
        hir::ExprKind::Boolean(value) => {
            if *value { "True".to_string() } else { "False".to_string() }
        }
        hir::ExprKind::Text(value) => format!("{value:?}"),
        hir::ExprKind::Name(name) => name.clone(),
        hir::ExprKind::List(items) => format!(
            "[{}]",
            items.iter().map(emit_expr).collect::<Vec<_>>().join(", ")
        ),
        hir::ExprKind::Map(entries) => format!(
            "{{{}}}",
            entries
                .iter()
                .map(|entry| format!("{}: {}", emit_expr(&entry.key), emit_expr(&entry.value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        hir::ExprKind::EnumValue {
            enum_name,
            variant_name,
            is_tagged,
            payload,
            ..
        } => {
            if *is_tagged {
                match payload {
                    Some(payload) => {
                        format!("{{\"kind\": {:?}, \"value\": {}}}", variant_name, emit_expr(payload))
                    }
                    None => format!("{{\"kind\": {:?}}}", variant_name),
                }
            } else {
                format!("{enum_name}.{variant_name}")
            }
        }
        hir::ExprKind::BuiltinCall { kind, arguments } => emit_builtin_call(kind, arguments),
        hir::ExprKind::Call { callee, arguments } => format!(
            "{}({})",
            emit_expr(callee),
            arguments.iter().map(emit_expr).collect::<Vec<_>>().join(", ")
        ),
        hir::ExprKind::Member { base, member } => format!("{}.{}", emit_expr(base), member),
        hir::ExprKind::Index { base, index } => match &base.ty {
            Type::Map(_, _) => format!("crust_get_map({}, {})", emit_expr(base), emit_expr(index)),
            Type::List(_) => format!("crust_get_list({}, {})", emit_expr(base), emit_expr(index)),
            _ => unreachable!("only list and map indexing is currently lowered"),
        },
        hir::ExprKind::Unary { op, expr } => match op {
            hir::UnaryOp::Negate => format!("-{}", emit_expr(expr)),
            hir::UnaryOp::Not => format!("not {}", emit_expr(expr)),
        },
        hir::ExprKind::Binary { op, left, right } => format!(
            "({} {} {})",
            emit_expr(left),
            emit_binary_op(op),
            emit_expr(right)
        ),
        hir::ExprKind::RecordLiteral { type_name, fields, .. } => format!(
            "{}({})",
            type_name,
            fields
                .iter()
                .map(|field| format!("{}={}", field.name, emit_expr(&field.value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        hir::ExprKind::Some(value) => format!("{{\"kind\": \"some\", \"value\": {}}}", emit_expr(value)),
        hir::ExprKind::None => String::from("{\"kind\": \"none\"}"),
        hir::ExprKind::Ok(value) => format!("{{\"kind\": \"ok\", \"value\": {}}}", emit_expr(value)),
        hir::ExprKind::Error(value) => {
            format!("{{\"kind\": \"error\", \"value\": {}}}", emit_expr(value))
        }
    }
}

fn emit_builtin_call(kind: &hir::BuiltinCallKind, arguments: &[hir::Expr]) -> String {
    match kind {
        hir::BuiltinCallKind::Length => format!("len({})", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Contains => format!(
            "{} in {}",
            emit_expr(&arguments[1]),
            emit_expr(&arguments[0])
        ),
        hir::BuiltinCallKind::Append => format!(
            "{} + [{}]",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::ToText => format!("str({})", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Get => match arguments[0].ty {
            Type::Map(_, _) => format!(
                "crust_get_map_optional({}, {})",
                emit_expr(&arguments[0]),
                emit_expr(&arguments[1])
            ),
            _ => format!(
                "crust_get_list_optional({}, {})",
                emit_expr(&arguments[0]),
                emit_expr(&arguments[1])
            ),
        },
        hir::BuiltinCallKind::IsSome => format!("{}[\"kind\"] == \"some\"", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::IsNone => format!("{}[\"kind\"] == \"none\"", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::ValueOr => format!(
            "({0}[\"value\"] if {0}[\"kind\"] == \"some\" else {1})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::IsOk => format!("{}[\"kind\"] == \"ok\"", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::IsError => format!("{}[\"kind\"] == \"error\"", emit_expr(&arguments[0])),
    }
}

fn emit_binary_op(op: &hir::BinaryOp) -> &'static str {
    match op {
        hir::BinaryOp::Add => "+",
        hir::BinaryOp::Subtract => "-",
        hir::BinaryOp::Multiply => "*",
        hir::BinaryOp::Divide => "/",
        hir::BinaryOp::Equal => "==",
        hir::BinaryOp::NotEqual => "!=",
        hir::BinaryOp::LessThan => "<",
        hir::BinaryOp::LessThanOrEqual => "<=",
        hir::BinaryOp::GreaterThan => ">",
        hir::BinaryOp::GreaterThanOrEqual => ">=",
        hir::BinaryOp::And => "and",
        hir::BinaryOp::Or => "or",
    }
}

fn emit_type(ty: &Type) -> String {
    match ty {
        Type::Integer => String::from("int"),
        Type::Decimal => String::from("float"),
        Type::Boolean => String::from("bool"),
        Type::Text => String::from("str"),
        Type::Nothing => String::from("None"),
        Type::Named(name) => name.clone(),
        Type::Applied(name, _) => name.clone(),
        Type::TypeParam(name) => name.clone(),
        Type::List(item) => format!("list[{}]", emit_type(item)),
        Type::Map(key, value) => format!("dict[{}, {}]", emit_type(key), emit_type(value)),
        Type::Optional(_) | Type::Result(_, _) => String::from("dict"),
    }
}

fn enum_is_plain(enm: &hir::EnumDecl) -> bool {
    enm.variants.iter().all(|variant| variant.payload_type.is_none())
}

fn emit_match_stmt(subject: &hir::Expr, arms: &[hir::MatchArm], depth: usize) -> String {
    let indent = "    ".repeat(depth);
    let subject_expr = emit_expr(subject);
    let mut out = String::new();
    for (index, arm) in arms.iter().enumerate() {
        let (condition, binding) = emit_match_condition(&subject_expr, &arm.pattern);
        out.push_str(&format!(
            "{indent}{} {}:\n",
            if index == 0 { "if" } else { "elif" },
            condition
        ));
        if let Some((binding_name, binding_value)) = binding {
            out.push_str(&format!("{indent}    {binding_name} = {binding_value}\n"));
        }
        out.push_str(&emit_nonempty_block(&arm.body, depth + 1));
    }
    out
}

fn emit_match_condition(
    subject_expr: &str,
    pattern: &hir::MatchPattern,
) -> (String, Option<(String, String)>) {
    match &pattern.kind {
        hir::MatchPatternKind::Some(binding) => (
            format!("{subject_expr}[\"kind\"] == \"some\""),
            binding
                .as_ref()
                .map(|binding| (binding.clone(), format!("{subject_expr}[\"value\"]"))),
        ),
        hir::MatchPatternKind::None => (format!("{subject_expr}[\"kind\"] == \"none\""), None),
        hir::MatchPatternKind::Ok(binding) => (
            format!("{subject_expr}[\"kind\"] == \"ok\""),
            binding
                .as_ref()
                .map(|binding| (binding.clone(), format!("{subject_expr}[\"value\"]"))),
        ),
        hir::MatchPatternKind::Error(binding) => (
            format!("{subject_expr}[\"kind\"] == \"error\""),
            binding
                .as_ref()
                .map(|binding| (binding.clone(), format!("{subject_expr}[\"value\"]"))),
        ),
        hir::MatchPatternKind::Variant {
            variant_name,
            binding,
            payload_type,
            ..
        } => (
            format!("{subject_expr}[\"kind\"] == {:?}", variant_name),
            if payload_type.is_some() {
                binding
                    .as_ref()
                    .map(|binding| (binding.clone(), format!("{subject_expr}[\"value\"]")))
            } else {
                None
            },
        ),
    }
}

fn module_uses_indexing(module: &hir::Module) -> bool {
    module.functions.iter().any(|function| block_uses_indexing(&function.body))
}

fn module_uses_safe_get(module: &hir::Module) -> bool {
    module.functions.iter().any(|function| block_uses_safe_get(&function.body))
}

fn block_uses_indexing(block: &hir::Block) -> bool {
    block.statements.iter().any(stmt_uses_indexing)
}

fn block_uses_safe_get(block: &hir::Block) -> bool {
    block.statements.iter().any(stmt_uses_safe_get)
}

fn stmt_uses_indexing(statement: &hir::Stmt) -> bool {
    match statement {
        hir::Stmt::Let { value, .. } => expr_uses_indexing(value),
        hir::Stmt::Set { value, .. } => expr_uses_indexing(value),
        hir::Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expr_uses_indexing(condition)
                || block_uses_indexing(then_block)
                || else_block.as_ref().is_some_and(block_uses_indexing)
        }
        hir::Stmt::While { condition, body, .. } => {
            expr_uses_indexing(condition) || block_uses_indexing(body)
        }
        hir::Stmt::ForEach { iterable, body, .. } => {
            expr_uses_indexing(iterable) || block_uses_indexing(body)
        }
        hir::Stmt::Return { value, .. } => value.as_ref().is_some_and(expr_uses_indexing),
        hir::Stmt::Match { subject, arms, .. } => {
            expr_uses_indexing(subject) || arms.iter().any(|arm| block_uses_indexing(&arm.body))
        }
        hir::Stmt::Expr { expr, .. } => expr_uses_indexing(expr),
    }
}

fn stmt_uses_safe_get(statement: &hir::Stmt) -> bool {
    match statement {
        hir::Stmt::Let { value, .. } => expr_uses_safe_get(value),
        hir::Stmt::Set { value, .. } => expr_uses_safe_get(value),
        hir::Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expr_uses_safe_get(condition)
                || block_uses_safe_get(then_block)
                || else_block.as_ref().is_some_and(block_uses_safe_get)
        }
        hir::Stmt::While { condition, body, .. } => {
            expr_uses_safe_get(condition) || block_uses_safe_get(body)
        }
        hir::Stmt::ForEach { iterable, body, .. } => {
            expr_uses_safe_get(iterable) || block_uses_safe_get(body)
        }
        hir::Stmt::Return { value, .. } => value.as_ref().is_some_and(expr_uses_safe_get),
        hir::Stmt::Match { subject, arms, .. } => {
            expr_uses_safe_get(subject) || arms.iter().any(|arm| block_uses_safe_get(&arm.body))
        }
        hir::Stmt::Expr { expr, .. } => expr_uses_safe_get(expr),
    }
}

fn expr_uses_indexing(expr: &hir::Expr) -> bool {
    match &expr.kind {
        hir::ExprKind::Index { .. } => true,
        hir::ExprKind::List(items) => items.iter().any(expr_uses_indexing),
        hir::ExprKind::Map(entries) => entries
            .iter()
            .any(|entry| expr_uses_indexing(&entry.key) || expr_uses_indexing(&entry.value)),
        hir::ExprKind::BuiltinCall { arguments, .. } => arguments.iter().any(expr_uses_indexing),
        hir::ExprKind::Call { callee, arguments } => {
            expr_uses_indexing(callee) || arguments.iter().any(expr_uses_indexing)
        }
        hir::ExprKind::Member { base, .. } => expr_uses_indexing(base),
        hir::ExprKind::Unary { expr, .. } => expr_uses_indexing(expr),
        hir::ExprKind::Binary { left, right, .. } => {
            expr_uses_indexing(left) || expr_uses_indexing(right)
        }
        hir::ExprKind::RecordLiteral { fields, .. } => {
            fields.iter().any(|field| expr_uses_indexing(&field.value))
        }
        hir::ExprKind::Some(value)
        | hir::ExprKind::Ok(value)
        | hir::ExprKind::Error(value) => expr_uses_indexing(value),
        hir::ExprKind::Integer(_)
        | hir::ExprKind::Decimal(_)
        | hir::ExprKind::Boolean(_)
        | hir::ExprKind::Text(_)
        | hir::ExprKind::Name(_)
        | hir::ExprKind::EnumValue { .. }
        | hir::ExprKind::None => false,
    }
}

fn expr_uses_safe_get(expr: &hir::Expr) -> bool {
    match &expr.kind {
        hir::ExprKind::BuiltinCall {
            kind: hir::BuiltinCallKind::Get,
            ..
        } => true,
        hir::ExprKind::BuiltinCall { arguments, .. } => arguments.iter().any(expr_uses_safe_get),
        hir::ExprKind::List(items) => items.iter().any(expr_uses_safe_get),
        hir::ExprKind::Map(entries) => entries
            .iter()
            .any(|entry| expr_uses_safe_get(&entry.key) || expr_uses_safe_get(&entry.value)),
        hir::ExprKind::Call { callee, arguments } => {
            expr_uses_safe_get(callee) || arguments.iter().any(expr_uses_safe_get)
        }
        hir::ExprKind::Member { base, .. } => expr_uses_safe_get(base),
        hir::ExprKind::Index { base, index } => {
            expr_uses_safe_get(base) || expr_uses_safe_get(index)
        }
        hir::ExprKind::Unary { expr, .. } => expr_uses_safe_get(expr),
        hir::ExprKind::Binary { left, right, .. } => {
            expr_uses_safe_get(left) || expr_uses_safe_get(right)
        }
        hir::ExprKind::RecordLiteral { fields, .. } => {
            fields.iter().any(|field| expr_uses_safe_get(&field.value))
        }
        hir::ExprKind::Some(value)
        | hir::ExprKind::Ok(value)
        | hir::ExprKind::Error(value) => expr_uses_safe_get(value),
        hir::ExprKind::Integer(_)
        | hir::ExprKind::Decimal(_)
        | hir::ExprKind::Boolean(_)
        | hir::ExprKind::Text(_)
        | hir::ExprKind::Name(_)
        | hir::ExprKind::EnumValue { .. }
        | hir::ExprKind::None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::emit_module;
    use crustacean_lowering::lower_program;
    use crustacean_parser::parse_source;
    use crustacean_source::SourceFile;

    #[test]
    fn emits_python_enums_and_functions() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.status

export define orderStatus as enum with
    pending
    paid
    cancelled
end

export define function normalizeStatus
    given wasPaid as boolean
    return orderStatus
begin
    if wasPaid then
        return orderStatus.paid
    end

    return orderStatus.pending
end
"#,
        );

        let parsed = parse_source(&source);
        let lowered = lower_program(&parsed.program);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let emitted = emit_module(&lowered.module);
        assert!(emitted.contains("from enum import Enum"));
        assert!(emitted.contains("class orderStatus(Enum):"));
        assert!(emitted.contains("paid = \"paid\""));
        assert!(emitted.contains("def normalizeStatus(wasPaid):"));
        assert!(emitted.contains("return orderStatus.pending"));
    }

    #[test]
    fn emits_python_checked_indexing_helpers() {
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
        let lowered = lower_program(&parsed.program);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let emitted = emit_module(&lowered.module);
        assert!(emitted.contains("def crust_get_list(value, index):"));
        assert!(emitted.contains("def crust_get_map(value, key):"));
        assert!(emitted.contains("numbers = [1, 2, 3]"));
        assert!(emitted.contains("return crust_get_map(scores, name)"));
    }
}
