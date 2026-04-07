use crustacean_hir as hir;
use crustacean_types::Type;

pub fn emit_module(module: &hir::Module) -> String {
    let mut out = String::new();

    if let Some(name) = &module.name {
        out.push_str(&format!("// module {name}\n\n"));
    }

    if module_uses_option(module) || module_uses_safe_get(module) {
        out.push_str("type CrustOption<T> = { kind: \"some\"; value: T } | { kind: \"none\" };\n\n");
    }

    if module_uses_result(module) {
        out.push_str(
            "type CrustResult<TOk, TError> = { kind: \"ok\"; value: TOk } | { kind: \"error\"; value: TError };\n\n",
        );
    }

    if module_uses_indexing(module) {
        out.push_str(
            "function crustGetList<T>(value: Array<T>, index: number): T {\n    if (!Number.isInteger(index) || index < 0 || index >= value.length) {\n        throw new Error(\"list index out of range\");\n    }\n\n    return value[index];\n}\n\n",
        );
        out.push_str(
            "function crustGetMap<K, V>(value: Map<K, V>, key: K): V {\n    if (!value.has(key)) {\n        throw new Error(\"map key not found\");\n    }\n\n    return value.get(key) as V;\n}\n\n",
        );
    }

    if module_uses_safe_get(module) {
        out.push_str(
            "function crustGetListOptional<T>(value: Array<T>, index: number): CrustOption<T> {\n    if (!Number.isInteger(index) || index < 0 || index >= value.length) {\n        return { kind: \"none\" };\n    }\n\n    return { kind: \"some\", value: value[index] };\n}\n\n",
        );
        out.push_str(
            "function crustGetMapOptional<K, V>(value: Map<K, V>, key: K): CrustOption<V> {\n    if (!value.has(key)) {\n        return { kind: \"none\" };\n    }\n\n    return { kind: \"some\", value: value.get(key) as V };\n}\n\n",
        );
    }

    for record in &module.records {
        out.push_str(&emit_record(record));
        out.push('\n');
    }

    for enm in &module.enums {
        out.push_str(&emit_enum(enm));
        out.push('\n');
    }

    for function in &module.functions {
        out.push_str(&emit_function(function));
        out.push('\n');
    }

    out.trim_end().to_string()
}

fn emit_record(record: &hir::RecordDecl) -> String {
    let export = if record.exported { "export " } else { "" };
    let mut out = format!(
        "{export}type {}{} = {{\n",
        record.name,
        emit_type_params(&record.type_params)
    );
    for field in &record.fields {
        out.push_str(&format!("    {}: {};\n", field.name, emit_type(&field.ty)));
    }
    out.push_str("};\n");
    out
}

fn emit_enum(enm: &hir::EnumDecl) -> String {
    let export = if enm.exported { "export " } else { "" };
    if enm.variants.iter().all(|variant| variant.payload_type.is_none()) {
        let variants = enm
            .variants
            .iter()
            .map(|variant| format!("{:?}", variant.name))
            .collect::<Vec<_>>()
            .join(" | ");
        return format!(
            "{export}type {}{} = {};\n",
            enm.name,
            emit_type_params(&enm.type_params),
            variants
        );
    }

    let variants = enm
        .variants
        .iter()
        .map(|variant| match &variant.payload_type {
            Some(payload_type) => format!(
                "{{ kind: {:?}; value: {} }}",
                variant.name,
                emit_type(payload_type)
            ),
            None => format!("{{ kind: {:?} }}", variant.name),
        })
        .collect::<Vec<_>>()
        .join(" | ");
    format!(
        "{export}type {}{} = {};\n",
        enm.name,
        emit_type_params(&enm.type_params),
        variants
    )
}

fn emit_function(function: &hir::FunctionDecl) -> String {
    let export = if function.exported { "export " } else { "" };
    let parameters = function
        .parameters
        .iter()
        .map(|param| format!("{}: {}", param.name, emit_type(&param.ty)))
        .collect::<Vec<_>>()
        .join(", ");

    let mut out = format!(
        "{export}function {}{}({parameters}): {} {{\n",
        function.name,
        emit_type_params(&function.type_params),
        emit_type(&function.return_type)
    );
    out.push_str(&emit_block(&function.body, 1));
    out.push_str("}\n");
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
        hir::Stmt::Let {
            name,
            mutable,
            value,
            ..
        } => format!(
            "{indent}{} {} = {};\n",
            if *mutable { "let" } else { "const" },
            name,
            emit_expr(value)
        ),
        hir::Stmt::Set { name, value, .. } => {
            format!("{indent}{name} = {};\n", emit_expr(value))
        }
        hir::Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            let mut out = format!("{indent}if ({}) {{\n", emit_expr(condition));
            out.push_str(&emit_block(then_block, depth + 1));
            out.push_str(&format!("{indent}}}"));
            if let Some(else_block) = else_block {
                out.push_str(" else {\n");
                out.push_str(&emit_block(else_block, depth + 1));
                out.push_str(&format!("{indent}}}\n"));
            } else {
                out.push('\n');
            }
            out
        }
        hir::Stmt::While { condition, body, .. } => {
            let mut out = format!("{indent}while ({}) {{\n", emit_expr(condition));
            out.push_str(&emit_block(body, depth + 1));
            out.push_str(&format!("{indent}}}\n"));
            out
        }
        hir::Stmt::ForEach {
            item_name,
            iterable,
            body,
            ..
        } => {
            let mut out = format!(
                "{indent}for (const {item_name} of {}) {{\n",
                emit_expr(iterable)
            );
            out.push_str(&emit_block(body, depth + 1));
            out.push_str(&format!("{indent}}}\n"));
            out
        }
        hir::Stmt::Return { value, .. } => match value {
            Some(value) => format!("{indent}return {};\n", emit_expr(value)),
            None => format!("{indent}return;\n"),
        },
        hir::Stmt::Match { subject, arms, .. } => {
            let subject_expr = emit_expr(subject);
            let mut out = String::new();
            for (index, arm) in arms.iter().enumerate() {
                let (condition, binding) = emit_match_condition(subject, &subject_expr, &arm.pattern);
                out.push_str(&format!(
                    "{indent}{}if ({condition}) {{\n",
                    if index == 0 { "" } else { "else " }
                ));
                if let Some((name, value_expr)) = binding {
                    out.push_str(&format!("{indent}    const {name} = {value_expr};\n"));
                }
                out.push_str(&emit_block(&arm.body, depth + 1));
                out.push_str(&format!("{indent}}}\n"));
            }
            out
        }
        hir::Stmt::Expr { expr, .. } => format!("{indent}{};\n", emit_expr(expr)),
    }
}

fn emit_expr(expr: &hir::Expr) -> String {
    match &expr.kind {
        hir::ExprKind::Integer(value) => value.to_string(),
        hir::ExprKind::Decimal(value) => value.clone(),
        hir::ExprKind::Boolean(value) => value.to_string(),
        hir::ExprKind::Text(value) => format!("{value:?}"),
        hir::ExprKind::Name(name) => name.clone(),
        hir::ExprKind::List(items) => format!(
            "[{}]",
            items.iter().map(emit_expr).collect::<Vec<_>>().join(", ")
        ),
        hir::ExprKind::Map(entries) => format!(
            "new Map([{}])",
            entries
                .iter()
                .map(|entry| format!("[{}, {}]", emit_expr(&entry.key), emit_expr(&entry.value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        hir::ExprKind::EnumValue {
            variant_name,
            payload,
            ..
        } => match payload {
            Some(payload) => format!("{{ kind: {variant_name:?}, value: {} }}", emit_expr(payload)),
            None => format!("{variant_name:?}"),
        },
        hir::ExprKind::BuiltinCall { kind, arguments } => emit_builtin_call(kind, arguments),
        hir::ExprKind::Call { callee, arguments } => format!(
            "{}({})",
            emit_expr(callee),
            arguments
                .iter()
                .map(emit_expr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        hir::ExprKind::Member { base, member } => format!("{}.{}", emit_expr(base), member),
        hir::ExprKind::Index { base, index } => match &base.ty {
            Type::Map(_, _) => format!("crustGetMap({}, {})", emit_expr(base), emit_expr(index)),
            Type::List(_) => format!("crustGetList({}, {})", emit_expr(base), emit_expr(index)),
            _ => unreachable!("only list and map indexing is currently lowered"),
        },
        hir::ExprKind::Unary { op, expr } => match op {
            hir::UnaryOp::Negate => format!("-{}", emit_expr(expr)),
            hir::UnaryOp::Not => format!("!{}", emit_expr(expr)),
        },
        hir::ExprKind::Binary { op, left, right } => format!(
            "({} {} {})",
            emit_expr(left),
            emit_binary_op(op),
            emit_expr(right)
        ),
        hir::ExprKind::RecordLiteral { fields, .. } => {
            let parts = fields
                .iter()
                .map(|field| format!("{}: {}", field.name, emit_expr(&field.value)))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{{ {parts} }}")
        }
        hir::ExprKind::Some(value) => {
            format!("{{ kind: \"some\", value: {} }}", emit_expr(value))
        }
        hir::ExprKind::None => String::from("{ kind: \"none\" }"),
        hir::ExprKind::Ok(value) => {
            format!("{{ kind: \"ok\", value: {} }}", emit_expr(value))
        }
        hir::ExprKind::Error(value) => {
            format!("{{ kind: \"error\", value: {} }}", emit_expr(value))
        }
    }
}

fn emit_builtin_call(kind: &hir::BuiltinCallKind, arguments: &[hir::Expr]) -> String {
    match kind {
        hir::BuiltinCallKind::Length => format!("{}.length", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Contains => match arguments[0].ty {
            Type::Map(_, _) => format!("{}.has({})", emit_expr(&arguments[0]), emit_expr(&arguments[1])),
            _ => format!(
                "{}.includes({})",
                emit_expr(&arguments[0]),
                emit_expr(&arguments[1])
            ),
        },
        hir::BuiltinCallKind::Append => format!(
            "[...{}, {}]",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::ToText => format!("String({})", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Get => match arguments[0].ty {
            Type::Map(_, _) => format!(
                "crustGetMapOptional({}, {})",
                emit_expr(&arguments[0]),
                emit_expr(&arguments[1])
            ),
            _ => format!(
                "crustGetListOptional({}, {})",
                emit_expr(&arguments[0]),
                emit_expr(&arguments[1])
            ),
        },
        hir::BuiltinCallKind::IsSome => format!("{}.kind === \"some\"", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::IsNone => format!("{}.kind === \"none\"", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::ValueOr => format!(
            "({0}.kind === \"some\" ? {0}.value : {1})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::IsOk => format!("{}.kind === \"ok\"", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::IsError => format!("{}.kind === \"error\"", emit_expr(&arguments[0])),
    }
}

fn emit_binary_op(op: &hir::BinaryOp) -> &'static str {
    match op {
        hir::BinaryOp::Add => "+",
        hir::BinaryOp::Subtract => "-",
        hir::BinaryOp::Multiply => "*",
        hir::BinaryOp::Divide => "/",
        hir::BinaryOp::Equal => "===",
        hir::BinaryOp::NotEqual => "!==",
        hir::BinaryOp::LessThan => "<",
        hir::BinaryOp::LessThanOrEqual => "<=",
        hir::BinaryOp::GreaterThan => ">",
        hir::BinaryOp::GreaterThanOrEqual => ">=",
        hir::BinaryOp::And => "&&",
        hir::BinaryOp::Or => "||",
    }
}

fn emit_type(ty: &Type) -> String {
    match ty {
        Type::Integer | Type::Decimal => String::from("number"),
        Type::Boolean => String::from("boolean"),
        Type::Text => String::from("string"),
        Type::Nothing => String::from("void"),
        Type::Named(name) => name.clone(),
        Type::Applied(name, arguments) => format!(
            "{}<{}>",
            name,
            arguments.iter().map(emit_type).collect::<Vec<_>>().join(", ")
        ),
        Type::TypeParam(name) => name.clone(),
        Type::List(item) => format!("Array<{}>", emit_type(item)),
        Type::Map(key, value) => format!("Map<{}, {}>", emit_type(key), emit_type(value)),
        Type::Optional(inner) => format!("CrustOption<{}>", emit_type(inner)),
        Type::Result(ok, error) => {
            format!("CrustResult<{}, {}>", emit_type(ok), emit_type(error))
        }
    }
}

fn module_uses_option(module: &hir::Module) -> bool {
    module
        .records
        .iter()
        .flat_map(|record| record.fields.iter().map(|field| &field.ty))
        .chain(module.functions.iter().flat_map(|function| {
            function
                .parameters
                .iter()
                .map(|param| &param.ty)
                .chain(std::iter::once(&function.return_type))
        }))
        .any(type_uses_option)
}

fn module_uses_result(module: &hir::Module) -> bool {
    module
        .records
        .iter()
        .flat_map(|record| record.fields.iter().map(|field| &field.ty))
        .chain(module.functions.iter().flat_map(|function| {
            function
                .parameters
                .iter()
                .map(|param| &param.ty)
                .chain(std::iter::once(&function.return_type))
        }))
        .any(type_uses_result)
}

fn type_uses_option(ty: &Type) -> bool {
    match ty {
        Type::Optional(_) => true,
        Type::Applied(_, arguments) => arguments.iter().any(type_uses_option),
        Type::List(inner) => type_uses_option(inner),
        Type::Map(key, value) => type_uses_option(key) || type_uses_option(value),
        Type::Result(ok, error) => type_uses_option(ok) || type_uses_option(error),
        _ => false,
    }
}

fn type_uses_result(ty: &Type) -> bool {
    match ty {
        Type::Result(_, _) => true,
        Type::Applied(_, arguments) => arguments.iter().any(type_uses_result),
        Type::List(inner) => type_uses_result(inner),
        Type::Map(key, value) => type_uses_result(key) || type_uses_result(value),
        Type::Optional(inner) => type_uses_result(inner),
        _ => false,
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

fn emit_type_params(type_params: &[String]) -> String {
    if type_params.is_empty() {
        String::new()
    } else {
        format!("<{}>", type_params.join(", "))
    }
}

fn emit_match_condition(
    subject: &hir::Expr,
    subject_expr: &str,
    pattern: &hir::MatchPattern,
) -> (String, Option<(String, String)>) {
    match &pattern.kind {
        hir::MatchPatternKind::Some(binding) => (
            format!("{subject_expr}.kind === \"some\""),
            binding
                .as_ref()
                .map(|binding| (binding.clone(), format!("{subject_expr}.value"))),
        ),
        hir::MatchPatternKind::None => (format!("{subject_expr}.kind === \"none\""), None),
        hir::MatchPatternKind::Ok(binding) => (
            format!("{subject_expr}.kind === \"ok\""),
            binding
                .as_ref()
                .map(|binding| (binding.clone(), format!("{subject_expr}.value"))),
        ),
        hir::MatchPatternKind::Error(binding) => (
            format!("{subject_expr}.kind === \"error\""),
            binding
                .as_ref()
                .map(|binding| (binding.clone(), format!("{subject_expr}.value"))),
        ),
        hir::MatchPatternKind::Variant {
            variant_name,
            binding,
            ..
        } => (
            format!("{subject_expr}.kind === {variant_name:?}"),
            binding
                .as_ref()
                .and_then(|binding| match &subject.ty {
                    Type::Named(_) | Type::Applied(_, _) => {
                        Some((binding.clone(), format!("{subject_expr}.value")))
                    }
                    _ => None,
                }),
        ),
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
    fn emits_records_functions_and_results() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.records

define user as record with
    id as integer
    name as text
    active as boolean
end

export define function createUser
    given id as integer
    and name as text
    return user
begin
    return user with
        id = id
        name = name
        active = true
end
"#,
        );

        let parsed = parse_source(&source);
        let lowered = lower_program(&parsed.program);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let emitted = emit_module(&lowered.module);
        assert!(emitted.contains("type user = {"));
        assert!(emitted.contains("export function createUser"));
        assert!(emitted.contains("return { id: id, name: name, active: true };"));
    }

    #[test]
    fn emits_enum_type_alias() {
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
        assert!(emitted.contains("export type orderStatus = \"pending\" | \"paid\" | \"cancelled\";"));
        assert!(emitted.contains("return \"paid\";"));
        assert!(emitted.contains("return \"pending\";"));
    }

    #[test]
    fn emits_list_map_and_indexing() {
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
        assert!(emitted.contains("const numbers = [1, 2, 3];"));
        assert!(emitted.contains("const scores = new Map([[\"ada\", 10], [\"grace\", 9]]);"));
        assert!(emitted.contains("function crustGetList<T>(value: Array<T>, index: number): T {"));
        assert!(emitted.contains("function crustGetMap<K, V>(value: Map<K, V>, key: K): V {"));
        assert!(emitted.contains("return crustGetList(numbers, 1);"));
        assert!(emitted.contains("return crustGetMap(scores, name);"));
    }

    #[test]
    fn emits_v0_3_generics_and_match() {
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
        let lowered = lower_program(&parsed.program);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let emitted = emit_module(&lowered.module);
        assert!(emitted.contains("type authResult = { kind: \"success\"; value: number } | { kind: \"invalidPassword\" } | { kind: \"lockedOut\"; value: string };"));
        assert!(emitted.contains("function first<T>(items: Array<T>): CrustOption<T> {"));
        assert!(emitted.contains("if (auth.kind === \"success\") {"));
        assert!(emitted.contains("const userId = auth.value;"));
        assert!(emitted.contains("if (auth.kind === \"lockedOut\") {"));
    }
}
