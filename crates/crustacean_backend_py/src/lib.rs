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
    let uses_task_types = module_uses_task_types(module);
    let uses_function_types = module_uses_function_types(module);
    if uses_task_types && uses_function_types {
        imports.push("from typing import Awaitable, Callable".to_string());
    } else if uses_task_types {
        imports.push("from typing import Awaitable".to_string());
    } else if uses_function_types {
        imports.push("from typing import Callable".to_string());
    }
    if module_uses_to_json(module) {
        imports.push("import json".to_string());
    }
    if module_uses_send_http(module) {
        imports.push("import urllib.error".to_string());
        imports.push("import urllib.parse".to_string());
        imports.push("import urllib.request".to_string());
    }
    if module_uses_read_text_file(module) {
        imports.push("import os".to_string());
    }
    if module_uses_time(module) {
        imports.push("import time".to_string());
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
    if module_uses_send_http(module) {
        helpers.push(
            "def crust_send_http(client, request):\n    try:\n        url = urllib.parse.urljoin(client.baseUrl, request.path)\n        data = request.body.encode(\"utf-8\") if request.body != \"\" else None\n        raw_request = urllib.request.Request(url, data=data, method=request.method)\n        for key, value in request.headers.items():\n            raw_request.add_header(key, value)\n        with urllib.request.urlopen(raw_request) as response:\n            headers = {key: value for key, value in response.headers.items()}\n            body = response.read().decode(\"utf-8\")\n            return {\"kind\": \"ok\", \"value\": httpResponse(status=response.getcode(), headers=headers, body=body)}\n    except urllib.error.URLError as error:\n        return {\"kind\": \"error\", \"value\": str(error)}".to_string(),
        );
    }
    if module_uses_read_text_file(module) {
        helpers.push(
            "def crust_read_text_file(file_system, file_path):\n    try:\n        full_path = os.path.join(file_system.basePath, file_path)\n        with open(full_path, \"r\", encoding=\"utf-8\") as handle:\n            return {\"kind\": \"ok\", \"value\": handle.read()}\n    except OSError as error:\n        return {\"kind\": \"error\", \"value\": str(error)}".to_string(),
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

    let prefix = if function.runs_asynchronously { "async " } else { "" };
    let mut out = format!("{prefix}def {}({parameters}):\n", function.name);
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
        hir::Stmt::SetCollection {
            collection,
            index,
            value,
            ..
        } => format!(
            "{indent}{}[{}] = {}\n",
            emit_expr(collection),
            emit_expr(index),
            emit_expr(value)
        ),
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
        hir::ExprKind::Pair { first, second } => {
            format!("({}, {})", emit_expr(first), emit_expr(second))
        }
        hir::ExprKind::Lambda {
            parameters, body, ..
        } => format!(
            "(lambda {}: {})",
            parameters
                .iter()
                .map(|param| param.name.clone())
                .collect::<Vec<_>>()
                .join(", "),
            emit_expr(body)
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
        hir::ExprKind::Call { callee, arguments, .. } => format!(
            "{}({})",
            emit_expr(callee),
            arguments.iter().map(emit_expr).collect::<Vec<_>>().join(", ")
        ),
        hir::ExprKind::Wait { expr } => format!("await {}", emit_expr(expr)),
        hir::ExprKind::Member { base, member } => match &base.ty {
            Type::Pair(_, _) if member == "first" => format!("{}[0]", emit_expr(base)),
            Type::Pair(_, _) if member == "second" => format!("{}[1]", emit_expr(base)),
            _ => format!("{}.{}", emit_expr(base), member),
        },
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
        hir::BuiltinCallKind::ToJson => format!(
            "json.dumps({}, sort_keys=True, separators=(\",\", \":\"))",
            emit_expr(&arguments[0])
        ),
        hir::BuiltinCallKind::SendHttp => format!(
            "crust_send_http({}, {})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::ReadTextFile => format!(
            "crust_read_text_file({}, {})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::StartsWith => {
            format!("{}.startswith({})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::EndsWith => {
            format!("{}.endswith({})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Trim => format!("{}.strip()", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Join => {
            format!("{}.join({})", emit_expr(&arguments[1]), emit_expr(&arguments[0]))
        }
        hir::BuiltinCallKind::Uppercase => format!("{}.upper()", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Lowercase => format!("{}.lower()", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Split => {
            format!("{}.split({})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::ReplaceAll => format!(
            "{}.replace({}, {})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1]),
            emit_expr(&arguments[2])
        ),
        hir::BuiltinCallKind::CurrentUnixSeconds => String::from("int(time.time())"),
        hir::BuiltinCallKind::CurrentUnixMilliseconds => String::from("int(time.time() * 1000)"),
        hir::BuiltinCallKind::Absolute => format!("abs({})", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Minimum => {
            format!("min({}, {})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Maximum => {
            format!("max({}, {})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Transform => {
            format!("list(map({}, {}))", emit_expr(&arguments[1]), emit_expr(&arguments[0]))
        }
        hir::BuiltinCallKind::Filter => {
            format!("list(filter({}, {}))", emit_expr(&arguments[1]), emit_expr(&arguments[0]))
        }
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
        Type::Function(parameters, return_type) => format!(
            "Callable[[{}], {}]",
            parameters
                .iter()
                .map(emit_type)
                .collect::<Vec<_>>()
                .join(", "),
            emit_type(return_type)
        ),
        Type::Pair(first, second) => format!("tuple[{}, {}]", emit_type(first), emit_type(second)),
        Type::Named(name) => name.clone(),
        Type::Applied(name, _) => name.clone(),
        Type::TypeParam(name) => name.clone(),
        Type::Task(inner) => format!("Awaitable[{}]", emit_type(inner)),
        Type::List(item) => format!("list[{}]", emit_type(item)),
        Type::Map(key, value) => format!("dict[{}, {}]", emit_type(key), emit_type(value)),
        Type::Optional(_) | Type::Result(_, _) => String::from("dict"),
    }
}

fn enum_is_plain(enm: &hir::EnumDecl) -> bool {
    enm.variants.iter().all(|variant| variant.payload_type.is_none())
}

fn module_uses_task_types(module: &hir::Module) -> bool {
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
        .any(type_uses_task)
}

fn module_uses_function_types(module: &hir::Module) -> bool {
    module
        .records
        .iter()
        .flat_map(|record| record.fields.iter().map(|field| &field.ty))
        .chain(module.aliases.iter().map(|alias| &alias.target))
        .chain(module.functions.iter().flat_map(|function| {
            function
                .parameters
                .iter()
                .map(|param| &param.ty)
                .chain(std::iter::once(&function.return_type))
        }))
        .any(type_uses_function)
}

fn module_uses_to_json(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_builtin_kind(&function.body, &hir::BuiltinCallKind::ToJson))
}

fn module_uses_send_http(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_builtin_kind(&function.body, &hir::BuiltinCallKind::SendHttp))
}

fn module_uses_read_text_file(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_builtin_kind(&function.body, &hir::BuiltinCallKind::ReadTextFile))
}

fn module_uses_time(module: &hir::Module) -> bool {
    module.functions.iter().any(|function| block_uses_time(&function.body))
}

fn block_uses_time(block: &hir::Block) -> bool {
    block.statements.iter().any(stmt_uses_time)
}

fn stmt_uses_time(statement: &hir::Stmt) -> bool {
    match statement {
        hir::Stmt::Let { value, .. } => expr_uses_time(value),
        hir::Stmt::Set { value, .. } => expr_uses_time(value),
        hir::Stmt::SetCollection {
            collection,
            index,
            value,
            ..
        } => expr_uses_time(collection) || expr_uses_time(index) || expr_uses_time(value),
        hir::Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expr_uses_time(condition)
                || block_uses_time(then_block)
                || else_block.as_ref().is_some_and(block_uses_time)
        }
        hir::Stmt::While { condition, body, .. } => {
            expr_uses_time(condition) || block_uses_time(body)
        }
        hir::Stmt::ForEach { iterable, body, .. } => {
            expr_uses_time(iterable) || block_uses_time(body)
        }
        hir::Stmt::Return { value, .. } => value.as_ref().is_some_and(expr_uses_time),
        hir::Stmt::Match { subject, arms, .. } => {
            expr_uses_time(subject) || arms.iter().any(|arm| block_uses_time(&arm.body))
        }
        hir::Stmt::Expr { expr, .. } => expr_uses_time(expr),
    }
}

fn expr_uses_time(expr: &hir::Expr) -> bool {
    match &expr.kind {
        hir::ExprKind::BuiltinCall {
            kind: hir::BuiltinCallKind::CurrentUnixSeconds
                | hir::BuiltinCallKind::CurrentUnixMilliseconds,
            ..
        } => true,
        hir::ExprKind::BuiltinCall { arguments, .. } => arguments.iter().any(expr_uses_time),
        hir::ExprKind::List(items) => items.iter().any(expr_uses_time),
        hir::ExprKind::Map(entries) => entries
            .iter()
            .any(|entry| expr_uses_time(&entry.key) || expr_uses_time(&entry.value)),
        hir::ExprKind::Pair { first, second } => expr_uses_time(first) || expr_uses_time(second),
        hir::ExprKind::Lambda { body, .. } => expr_uses_time(body),
        hir::ExprKind::Call { callee, arguments, .. } => {
            expr_uses_time(callee) || arguments.iter().any(expr_uses_time)
        }
        hir::ExprKind::Wait { expr } => expr_uses_time(expr),
        hir::ExprKind::Member { base, .. } => expr_uses_time(base),
        hir::ExprKind::Index { base, index } => expr_uses_time(base) || expr_uses_time(index),
        hir::ExprKind::Unary { expr, .. } => expr_uses_time(expr),
        hir::ExprKind::Binary { left, right, .. } => expr_uses_time(left) || expr_uses_time(right),
        hir::ExprKind::RecordLiteral { fields, .. } => fields.iter().any(|field| expr_uses_time(&field.value)),
        hir::ExprKind::Some(value)
        | hir::ExprKind::Ok(value)
        | hir::ExprKind::Error(value) => expr_uses_time(value),
        hir::ExprKind::Integer(_)
        | hir::ExprKind::Decimal(_)
        | hir::ExprKind::Boolean(_)
        | hir::ExprKind::Text(_)
        | hir::ExprKind::Name(_)
        | hir::ExprKind::EnumValue { .. }
        | hir::ExprKind::None => false,
    }
}

fn block_uses_builtin_kind(block: &hir::Block, kind: &hir::BuiltinCallKind) -> bool {
    block.statements.iter().any(|statement| stmt_uses_builtin_kind(statement, kind))
}

fn stmt_uses_builtin_kind(statement: &hir::Stmt, kind: &hir::BuiltinCallKind) -> bool {
    match statement {
        hir::Stmt::Let { value, .. } => expr_uses_builtin_kind(value, kind),
        hir::Stmt::Set { value, .. } => expr_uses_builtin_kind(value, kind),
        hir::Stmt::SetCollection {
            collection,
            index,
            value,
            ..
        } => {
            expr_uses_builtin_kind(collection, kind)
                || expr_uses_builtin_kind(index, kind)
                || expr_uses_builtin_kind(value, kind)
        }
        hir::Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expr_uses_builtin_kind(condition, kind)
                || block_uses_builtin_kind(then_block, kind)
                || else_block
                    .as_ref()
                    .is_some_and(|block| block_uses_builtin_kind(block, kind))
        }
        hir::Stmt::While { condition, body, .. } => {
            expr_uses_builtin_kind(condition, kind) || block_uses_builtin_kind(body, kind)
        }
        hir::Stmt::ForEach { iterable, body, .. } => {
            expr_uses_builtin_kind(iterable, kind) || block_uses_builtin_kind(body, kind)
        }
        hir::Stmt::Return { value, .. } => value
            .as_ref()
            .is_some_and(|value| expr_uses_builtin_kind(value, kind)),
        hir::Stmt::Match { subject, arms, .. } => {
            expr_uses_builtin_kind(subject, kind)
                || arms
                    .iter()
                    .any(|arm| block_uses_builtin_kind(&arm.body, kind))
        }
        hir::Stmt::Expr { expr, .. } => expr_uses_builtin_kind(expr, kind),
    }
}

fn expr_uses_builtin_kind(expr: &hir::Expr, kind: &hir::BuiltinCallKind) -> bool {
    match &expr.kind {
        hir::ExprKind::BuiltinCall {
            kind: expr_kind,
            arguments,
        } => expr_kind == kind || arguments.iter().any(|argument| expr_uses_builtin_kind(argument, kind)),
        hir::ExprKind::List(items) => items.iter().any(|item| expr_uses_builtin_kind(item, kind)),
        hir::ExprKind::Map(entries) => entries.iter().any(|entry| {
            expr_uses_builtin_kind(&entry.key, kind) || expr_uses_builtin_kind(&entry.value, kind)
        }),
        hir::ExprKind::Pair { first, second } => {
            expr_uses_builtin_kind(first, kind) || expr_uses_builtin_kind(second, kind)
        }
        hir::ExprKind::Lambda { body, .. } => expr_uses_builtin_kind(body, kind),
        hir::ExprKind::Call { callee, arguments, .. } => {
            expr_uses_builtin_kind(callee, kind)
                || arguments
                    .iter()
                    .any(|argument| expr_uses_builtin_kind(argument, kind))
        }
        hir::ExprKind::Wait { expr } => expr_uses_builtin_kind(expr, kind),
        hir::ExprKind::Member { base, .. } => expr_uses_builtin_kind(base, kind),
        hir::ExprKind::Index { base, index } => {
            expr_uses_builtin_kind(base, kind) || expr_uses_builtin_kind(index, kind)
        }
        hir::ExprKind::Unary { expr, .. } => expr_uses_builtin_kind(expr, kind),
        hir::ExprKind::Binary { left, right, .. } => {
            expr_uses_builtin_kind(left, kind) || expr_uses_builtin_kind(right, kind)
        }
        hir::ExprKind::RecordLiteral { fields, .. } => fields
            .iter()
            .any(|field| expr_uses_builtin_kind(&field.value, kind)),
        hir::ExprKind::Some(value)
        | hir::ExprKind::Ok(value)
        | hir::ExprKind::Error(value) => expr_uses_builtin_kind(value, kind),
        hir::ExprKind::Integer(_)
        | hir::ExprKind::Decimal(_)
        | hir::ExprKind::Boolean(_)
        | hir::ExprKind::Text(_)
        | hir::ExprKind::Name(_)
        | hir::ExprKind::EnumValue { .. }
        | hir::ExprKind::None => false,
    }
}

fn type_uses_function(ty: &Type) -> bool {
    match ty {
        Type::Function(parameters, return_type) => {
            let _ = (parameters, return_type);
            true
        }
        Type::Task(inner) | Type::List(inner) | Type::Optional(inner) => type_uses_function(inner),
        Type::Pair(first, second) => type_uses_function(first) || type_uses_function(second),
        Type::Applied(_, arguments) => arguments.iter().any(type_uses_function),
        Type::Map(key, value) | Type::Result(key, value) => {
            type_uses_function(key) || type_uses_function(value)
        }
        _ => false,
    }
}

fn type_uses_task(ty: &Type) -> bool {
    match ty {
        Type::Task(_) => true,
        Type::Function(parameters, return_type) => {
            parameters.iter().any(type_uses_task) || type_uses_task(return_type)
        }
        Type::Applied(_, arguments) => arguments.iter().any(type_uses_task),
        Type::List(inner) | Type::Optional(inner) => type_uses_task(inner),
        Type::Pair(first, second) => type_uses_task(first) || type_uses_task(second),
        Type::Map(key, value) | Type::Result(key, value) => {
            type_uses_task(key) || type_uses_task(value)
        }
        _ => false,
    }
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
        hir::MatchPatternKind::Wildcard => (String::from("True"), None),
        hir::MatchPatternKind::Integer(value) => (format!("{subject_expr} == {value}"), None),
        hir::MatchPatternKind::Decimal(value) => (format!("{subject_expr} == {value}"), None),
        hir::MatchPatternKind::Boolean(value) => (
            format!("{subject_expr} == {}", if *value { "True" } else { "False" }),
            None,
        ),
        hir::MatchPatternKind::Text(value) => (format!("{subject_expr} == {value:?}"), None),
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
        hir::Stmt::SetCollection {
            collection,
            index,
            value,
            ..
        } => expr_uses_indexing(collection) || expr_uses_indexing(index) || expr_uses_indexing(value),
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
        hir::Stmt::SetCollection {
            collection,
            index,
            value,
            ..
        } => expr_uses_safe_get(collection) || expr_uses_safe_get(index) || expr_uses_safe_get(value),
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
        hir::ExprKind::Pair { first, second } => {
            expr_uses_indexing(first) || expr_uses_indexing(second)
        }
        hir::ExprKind::Lambda { body, .. } => expr_uses_indexing(body),
        hir::ExprKind::BuiltinCall { arguments, .. } => arguments.iter().any(expr_uses_indexing),
        hir::ExprKind::Call { callee, arguments, .. } => {
            expr_uses_indexing(callee) || arguments.iter().any(expr_uses_indexing)
        }
        hir::ExprKind::Wait { expr } => expr_uses_indexing(expr),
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
        hir::ExprKind::Pair { first, second } => {
            expr_uses_safe_get(first) || expr_uses_safe_get(second)
        }
        hir::ExprKind::Lambda { body, .. } => expr_uses_safe_get(body),
        hir::ExprKind::Call { callee, arguments, .. } => {
            expr_uses_safe_get(callee) || arguments.iter().any(expr_uses_safe_get)
        }
        hir::ExprKind::Wait { expr } => expr_uses_safe_get(expr),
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

function normalizeStatus
    visibility public
    parameter wasPaid as boolean
    returns orderStatus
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

function lookupScore
    visibility public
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
