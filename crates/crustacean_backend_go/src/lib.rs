use std::collections::HashMap;

use crustacean_hir as hir;
use crustacean_types::Type;

pub fn emit_module(module: &hir::Module) -> String {
    let names = NameRegistry::from_module(module);
    let mut out = String::new();

    out.push_str(&format!("package {}\n\n", emit_package_name(module)));

    let mut imports = Vec::new();
    if module_uses_strings_package(module) {
        imports.push("\"strings\"");
    }
    if module_uses_to_json(module) {
        imports.push("\"encoding/json\"");
    }
    if module_uses_send_http(module) {
        imports.push("\"bytes\"");
        imports.push("\"io\"");
        imports.push("\"net/http\"");
    }
    if module_uses_read_text_file(module) {
        imports.push("\"os\"");
        imports.push("\"path/filepath\"");
    }
    if module_uses_time_package(module) {
        imports.push("\"time\"");
    }
    if module_uses_to_text(module) {
        imports.push("\"fmt\"");
    }
    if module_uses_list_contains(module) {
        imports.push("\"reflect\"");
    }
    if !imports.is_empty() {
        out.push_str("import (\n");
        for import in imports {
            out.push_str(&format!("    {import}\n"));
        }
        out.push_str(")\n\n");
    }

    if module_uses_option(module) || module_uses_safe_get(module) {
        out.push_str(
            "type CrustOption[T any] struct {\n    Kind string\n    Value T\n}\n\n",
        );
    }

    if module_uses_result(module) {
        out.push_str(
            "type CrustResult[TOk any, TError any] struct {\n    Kind string\n    Ok TOk\n    Error TError\n}\n\n",
        );
    }

    if module_uses_pair(module) {
        out.push_str(
            "type CrustPair[TFirst any, TSecond any] struct {\n    First TFirst\n    Second TSecond\n}\n\n",
        );
    }

    if module_uses_indexing(module) {
        out.push_str(
            "func crustGetList[T any](value []T, index int) T {\n    if index < 0 || index >= len(value) {\n        panic(\"list index out of range\")\n    }\n    return value[index]\n}\n\n",
        );
        out.push_str(
            "func crustGetMap[K comparable, V any](value map[K]V, key K) V {\n    result, ok := value[key]\n    if !ok {\n        panic(\"map key not found\")\n    }\n    return result\n}\n\n",
        );
    }

    if module_uses_safe_get(module) {
        out.push_str(
            "func crustGetListOptional[T any](value []T, index int) CrustOption[T] {\n    if index < 0 || index >= len(value) {\n        return CrustOption[T]{Kind: \"none\"}\n    }\n    return CrustOption[T]{Kind: \"some\", Value: value[index]}\n}\n\n",
        );
        out.push_str(
            "func crustGetMapOptional[K comparable, V any](value map[K]V, key K) CrustOption[V] {\n    result, ok := value[key]\n    if !ok {\n        return CrustOption[V]{Kind: \"none\"}\n    }\n    return CrustOption[V]{Kind: \"some\", Value: result}\n}\n\n",
        );
    }

    if module_uses_list_contains(module) {
        out.push_str(
            "func crustContainsList[T any](value []T, item T) bool {\n    for _, candidate := range value {\n        if reflect.DeepEqual(candidate, item) {\n            return true\n        }\n    }\n    return false\n}\n\n",
        );
    }

    if module_uses_map_contains(module) {
        out.push_str(
            "func crustMapContains[K comparable, V any](value map[K]V, key K) bool {\n    _, ok := value[key]\n    return ok\n}\n\n",
        );
    }

    if module_uses_append(module) {
        out.push_str(
            "func crustAppend[T any](value []T, item T) []T {\n    result := append([]T{}, value...)\n    result = append(result, item)\n    return result\n}\n\n",
        );
    }

    if module_uses_transform(module) || module_uses_filter(module) {
        out.push_str(
            "func crustTransform[TIn any, TOut any](value []TIn, transform func(TIn) TOut) []TOut {\n    result := make([]TOut, 0, len(value))\n    for _, item := range value {\n        result = append(result, transform(item))\n    }\n    return result\n}\n\n",
        );
        out.push_str(
            "func crustFilter[T any](value []T, predicate func(T) bool) []T {\n    result := make([]T, 0, len(value))\n    for _, item := range value {\n        if predicate(item) {\n            result = append(result, item)\n        }\n    }\n    return result\n}\n\n",
        );
    }

    if module_uses_numeric_helpers(module) {
        out.push_str(
            "type crustNumber interface {\n    ~int | ~float64\n}\n\nfunc crustAbs[T crustNumber](value T) T {\n    if value < 0 {\n        return -value\n    }\n    return value\n}\n\nfunc crustMin[T crustNumber](left T, right T) T {\n    if left < right {\n        return left\n    }\n    return right\n}\n\nfunc crustMax[T crustNumber](left T, right T) T {\n    if left > right {\n        return left\n    }\n    return right\n}\n\n",
        );
    }

    if module_uses_value_or(module) {
        out.push_str(
            "func crustValueOr[T any](value CrustOption[T], fallback T) T {\n    if value.Kind == \"some\" {\n        return value.Value\n    }\n    return fallback\n}\n\n",
        );
    }

    if module_uses_to_json(module) {
        out.push_str(
            "func crustToJson[T any](value T) string {\n    result, err := json.Marshal(value)\n    if err != nil {\n        panic(\"json encoding failed\")\n    }\n    return string(result)\n}\n\n",
        );
    }

    if module_uses_send_http(module) {
        out.push_str(
            "func crustSendHttp(client HttpClient, request HttpRequest) CrustResult[HttpResponse, string] {\n    req, err := http.NewRequest(request.Method, client.BaseUrl+request.Path, bytes.NewBufferString(request.Body))\n    if err != nil {\n        return CrustResult[HttpResponse, string]{Kind: \"error\", Error: err.Error()}\n    }\n    for key, value := range request.Headers {\n        req.Header.Set(key, value)\n    }\n    response, err := http.DefaultClient.Do(req)\n    if err != nil {\n        return CrustResult[HttpResponse, string]{Kind: \"error\", Error: err.Error()}\n    }\n    defer response.Body.Close()\n    payload, err := io.ReadAll(response.Body)\n    if err != nil {\n        return CrustResult[HttpResponse, string]{Kind: \"error\", Error: err.Error()}\n    }\n    headers := map[string]string{}\n    for key, values := range response.Header {\n        if len(values) > 0 {\n            headers[key] = values[0]\n        }\n    }\n    return CrustResult[HttpResponse, string]{Kind: \"ok\", Ok: HttpResponse{Status: response.StatusCode, Headers: headers, Body: string(payload)}}\n}\n\n",
        );
    }

    if module_uses_read_text_file(module) {
        out.push_str(
            "func crustReadTextFile(fileSystem FileSystem, filePath string) CrustResult[string, string] {\n    fullPath := filepath.Join(fileSystem.BasePath, filePath)\n    data, err := os.ReadFile(fullPath)\n    if err != nil {\n        return CrustResult[string, string]{Kind: \"error\", Error: err.Error()}\n    }\n    return CrustResult[string, string]{Kind: \"ok\", Ok: string(data)}\n}\n\n",
        );
    }

    for record in &module.records {
        out.push_str(&emit_record(record, &names));
        out.push('\n');
    }

    for enm in &module.enums {
        out.push_str(&emit_enum(enm, &names));
        out.push('\n');
    }

    for function in &module.functions {
        out.push_str(&emit_function(function, &names));
        out.push('\n');
    }

    out.trim_end().to_string()
}

fn emit_record(record: &hir::RecordDecl, names: &NameRegistry) -> String {
    let mut out = format!(
        "type {}{} struct {{\n",
        names.type_name(&record.name),
        emit_go_decl_type_params(&record.type_params)
    );
    for field in &record.fields {
        out.push_str(&format!("    {} {}\n", field.name, emit_type(&field.ty, names)));
    }
    out.push_str("}\n");
    out
}

fn emit_enum(enm: &hir::EnumDecl, names: &NameRegistry) -> String {
    let type_name = names.type_name(&enm.name);
    if enm.variants.iter().any(|variant| variant.payload_type.is_some()) {
        let mut out = format!(
            "type {}{} struct {{\n    Kind string\n",
            type_name,
            emit_go_decl_type_params(&enm.type_params)
        );
        for variant in &enm.variants {
            if let Some(payload_type) = &variant.payload_type {
                out.push_str(&format!(
                    "    {} {}\n",
                    emit_tagged_variant_field_name(&variant.name),
                    emit_type(payload_type, names)
                ));
            }
        }
        out.push_str("}\n");
        return out;
    }
    let mut out = format!("type {} string\n\nconst (\n", type_name);
    for variant in &enm.variants {
        out.push_str(&format!(
            "    {} {} = {:?}\n",
            emit_enum_variant_name(&type_name, &variant.name),
            type_name,
            variant.name
        ));
    }
    out.push_str(")\n");
    out
}

fn emit_function(function: &hir::FunctionDecl, names: &NameRegistry) -> String {
    let parameters = function
        .parameters
        .iter()
        .map(|param| format!("{} {}", param.name, emit_type(&param.ty, names)))
        .collect::<Vec<_>>()
        .join(", ");

    let mut out = format!(
        "func {}{}({parameters}) {} {{\n",
        names.function_name(&function.name),
        emit_go_decl_type_params(&function.type_params),
        emit_type(&function.return_type, names)
    );
    out.push_str(&emit_block(&function.body, names, 1));
    out.push_str("}\n");
    out
}

fn emit_block(block: &hir::Block, names: &NameRegistry, depth: usize) -> String {
    let mut out = String::new();
    for statement in &block.statements {
        out.push_str(&emit_stmt(statement, names, depth));
    }
    out
}

fn emit_stmt(statement: &hir::Stmt, names: &NameRegistry, depth: usize) -> String {
    let indent = "    ".repeat(depth);
    match statement {
        hir::Stmt::Let {
            name, ty, value, ..
        } => format!(
            "{indent}var {name} {} = {}\n",
            emit_type(ty, names),
            emit_expr(value, names)
        ),
        hir::Stmt::Set { name, value, .. } => {
            format!("{indent}{name} = {}\n", emit_expr(value, names))
        }
        hir::Stmt::SetCollection {
            collection,
            index,
            value,
            ..
        } => format!(
            "{indent}{}[{}] = {}\n",
            emit_expr(collection, names),
            emit_expr(index, names),
            emit_expr(value, names)
        ),
        hir::Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            let mut out = format!("{indent}if {} {{\n", emit_expr(condition, names));
            out.push_str(&emit_block(then_block, names, depth + 1));
            out.push_str(&format!("{indent}}}"));
            if let Some(else_block) = else_block {
                out.push_str(" else {\n");
                out.push_str(&emit_block(else_block, names, depth + 1));
                out.push_str(&format!("{indent}}}\n"));
            } else {
                out.push('\n');
            }
            out
        }
        hir::Stmt::While { condition, body, .. } => {
            let mut out = format!("{indent}for {} {{\n", emit_expr(condition, names));
            out.push_str(&emit_block(body, names, depth + 1));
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
                "{indent}for _, {item_name} := range {} {{\n",
                emit_expr(iterable, names)
            );
            out.push_str(&emit_block(body, names, depth + 1));
            out.push_str(&format!("{indent}}}\n"));
            out
        }
        hir::Stmt::Return { value, .. } => match value {
            Some(value) => format!("{indent}return {}\n", emit_expr(value, names)),
            None => format!("{indent}return\n"),
        },
        hir::Stmt::Match { subject, arms, .. } => emit_match_stmt(subject, arms, names, depth),
        hir::Stmt::Expr { expr, .. } => format!("{indent}{}\n", emit_expr(expr, names)),
    }
}

fn emit_expr(expr: &hir::Expr, names: &NameRegistry) -> String {
    match &expr.kind {
        hir::ExprKind::Integer(value) => value.to_string(),
        hir::ExprKind::Decimal(value) => value.clone(),
        hir::ExprKind::Boolean(value) => value.to_string(),
        hir::ExprKind::Text(value) => format!("{value:?}"),
        hir::ExprKind::Name(name) => names.value_name(name),
        hir::ExprKind::List(items) => format!(
            "{}{{{}}}",
            emit_slice_type(&expr.ty, names),
            items.iter()
                .map(|item| emit_expr(item, names))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        hir::ExprKind::Map(entries) => format!(
            "{}{{{}}}",
            emit_map_type(&expr.ty, names),
            entries
                .iter()
                .map(|entry| format!("{}: {}", emit_expr(&entry.key, names), emit_expr(&entry.value, names)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        hir::ExprKind::Pair { first, second } => format!(
            "{}{{First: {}, Second: {}}}",
            emit_type(&expr.ty, names),
            emit_expr(first, names),
            emit_expr(second, names)
        ),
        hir::ExprKind::Lambda {
            parameters,
            return_type,
            body,
        } => {
            let params = parameters
                .iter()
                .map(|param| format!("{} {}", param.name, emit_type(&param.ty, names)))
                .collect::<Vec<_>>()
                .join(", ");
            let return_type = emit_type(return_type, names);
            if return_type.is_empty() {
                format!("func({params}) {{ return {} }}", emit_expr(body, names))
            } else {
                format!(
                    "func({params}) {return_type} {{ return {} }}",
                    emit_expr(body, names)
                )
            }
        }
        hir::ExprKind::EnumValue {
            enum_name,
            variant_name,
            is_tagged,
            payload,
            ..
        } => {
            if *is_tagged {
                let mut fields = vec![format!("Kind: {:?}", variant_name)];
                if let Some(payload) = payload {
                    fields.push(format!(
                        "{}: {}",
                        emit_tagged_variant_field_name(variant_name),
                        emit_expr(payload, names)
                    ));
                }
                format!("{}{{{}}}", emit_type(&expr.ty, names), fields.join(", "))
            } else {
                emit_enum_variant_name(&names.type_name(enum_name), variant_name)
            }
        }
        hir::ExprKind::BuiltinCall { kind, arguments } => emit_builtin_call(kind, arguments, names),
        hir::ExprKind::Call { callee, arguments, .. } => format!(
            "{}({})",
            emit_expr(callee, names),
            arguments
                .iter()
                .map(|arg| emit_expr(arg, names))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        hir::ExprKind::Wait { expr } => emit_expr(expr, names),
        hir::ExprKind::Member { base, member } => match &base.ty {
            Type::Pair(_, _) if member == "first" => format!("{}.First", emit_expr(base, names)),
            Type::Pair(_, _) if member == "second" => format!("{}.Second", emit_expr(base, names)),
            _ => format!("{}.{}", emit_expr(base, names), member),
        },
        hir::ExprKind::Index { base, index } => match &base.ty {
            Type::Map(_, _) => {
                format!("crustGetMap({}, {})", emit_expr(base, names), emit_expr(index, names))
            }
            Type::List(_) => {
                format!("crustGetList({}, {})", emit_expr(base, names), emit_expr(index, names))
            }
            _ => unreachable!("only list and map indexing is currently lowered"),
        },
        hir::ExprKind::Unary { op, expr } => match op {
            hir::UnaryOp::Negate => format!("-{}", emit_expr(expr, names)),
            hir::UnaryOp::Not => format!("!{}", emit_expr(expr, names)),
        },
        hir::ExprKind::Binary { op, left, right } => format!(
            "({} {} {})",
            emit_expr(left, names),
            emit_binary_op(op),
            emit_expr(right, names)
        ),
        hir::ExprKind::RecordLiteral { type_name, fields, .. } => format!(
            "{}{{{}}}",
            names.type_name(type_name),
            fields
                .iter()
                .map(|field| format!("{}: {}", field.name, emit_expr(&field.value, names)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        hir::ExprKind::Some(value) => format!(
            "CrustOption[{}]{{Kind: \"some\", Value: {}}}",
            emit_inner_optional_type(&expr.ty, names),
            emit_expr(value, names)
        ),
        hir::ExprKind::None => format!(
            "CrustOption[{}]{{Kind: \"none\"}}",
            emit_inner_optional_type(&expr.ty, names)
        ),
        hir::ExprKind::Ok(value) => format!(
            "CrustResult[{}, {}]{{Kind: \"ok\", Ok: {}}}",
            emit_result_ok_type(&expr.ty, names),
            emit_result_error_type(&expr.ty, names),
            emit_expr(value, names)
        ),
        hir::ExprKind::Error(value) => format!(
            "CrustResult[{}, {}]{{Kind: \"error\", Error: {}}}",
            emit_result_ok_type(&expr.ty, names),
            emit_result_error_type(&expr.ty, names),
            emit_expr(value, names)
        ),
    }
}

fn emit_builtin_call(
    kind: &hir::BuiltinCallKind,
    arguments: &[hir::Expr],
    names: &NameRegistry,
) -> String {
    match kind {
        hir::BuiltinCallKind::Length => format!("len({})", emit_expr(&arguments[0], names)),
        hir::BuiltinCallKind::Contains => match arguments[0].ty {
            Type::Text => format!(
                "strings.Contains({}, {})",
                emit_expr(&arguments[0], names),
                emit_expr(&arguments[1], names)
            ),
            Type::Map(_, _) => format!(
                "crustMapContains({}, {})",
                emit_expr(&arguments[0], names),
                emit_expr(&arguments[1], names)
            ),
            _ => format!(
                "crustContainsList({}, {})",
                emit_expr(&arguments[0], names),
                emit_expr(&arguments[1], names)
            ),
        },
        hir::BuiltinCallKind::Append => format!(
            "crustAppend({}, {})",
            emit_expr(&arguments[0], names),
            emit_expr(&arguments[1], names)
        ),
        hir::BuiltinCallKind::ToText => format!("fmt.Sprint({})", emit_expr(&arguments[0], names)),
        hir::BuiltinCallKind::ToJson => format!("crustToJson({})", emit_expr(&arguments[0], names)),
        hir::BuiltinCallKind::SendHttp => format!(
            "crustSendHttp({}, {})",
            emit_expr(&arguments[0], names),
            emit_expr(&arguments[1], names)
        ),
        hir::BuiltinCallKind::ReadTextFile => format!(
            "crustReadTextFile({}, {})",
            emit_expr(&arguments[0], names),
            emit_expr(&arguments[1], names)
        ),
        hir::BuiltinCallKind::StartsWith => format!(
            "strings.HasPrefix({}, {})",
            emit_expr(&arguments[0], names),
            emit_expr(&arguments[1], names)
        ),
        hir::BuiltinCallKind::EndsWith => format!(
            "strings.HasSuffix({}, {})",
            emit_expr(&arguments[0], names),
            emit_expr(&arguments[1], names)
        ),
        hir::BuiltinCallKind::Trim => format!("strings.TrimSpace({})", emit_expr(&arguments[0], names)),
        hir::BuiltinCallKind::Join => format!(
            "strings.Join({}, {})",
            emit_expr(&arguments[0], names),
            emit_expr(&arguments[1], names)
        ),
        hir::BuiltinCallKind::Uppercase => {
            format!("strings.ToUpper({})", emit_expr(&arguments[0], names))
        }
        hir::BuiltinCallKind::Lowercase => {
            format!("strings.ToLower({})", emit_expr(&arguments[0], names))
        }
        hir::BuiltinCallKind::Split => format!(
            "strings.Split({}, {})",
            emit_expr(&arguments[0], names),
            emit_expr(&arguments[1], names)
        ),
        hir::BuiltinCallKind::ReplaceAll => format!(
            "strings.ReplaceAll({}, {}, {})",
            emit_expr(&arguments[0], names),
            emit_expr(&arguments[1], names),
            emit_expr(&arguments[2], names)
        ),
        hir::BuiltinCallKind::CurrentUnixSeconds => String::from("time.Now().Unix()"),
        hir::BuiltinCallKind::CurrentUnixMilliseconds => String::from("time.Now().UnixMilli()"),
        hir::BuiltinCallKind::Absolute => format!("crustAbs({})", emit_expr(&arguments[0], names)),
        hir::BuiltinCallKind::Minimum => {
            format!("crustMin({}, {})", emit_expr(&arguments[0], names), emit_expr(&arguments[1], names))
        }
        hir::BuiltinCallKind::Maximum => {
            format!("crustMax({}, {})", emit_expr(&arguments[0], names), emit_expr(&arguments[1], names))
        }
        hir::BuiltinCallKind::Transform => format!(
            "crustTransform({}, {})",
            emit_expr(&arguments[0], names),
            emit_expr(&arguments[1], names)
        ),
        hir::BuiltinCallKind::Filter => format!(
            "crustFilter({}, {})",
            emit_expr(&arguments[0], names),
            emit_expr(&arguments[1], names)
        ),
        hir::BuiltinCallKind::Get => match arguments[0].ty {
            Type::Map(_, _) => format!(
                "crustGetMapOptional({}, {})",
                emit_expr(&arguments[0], names),
                emit_expr(&arguments[1], names)
            ),
            _ => format!(
                "crustGetListOptional({}, {})",
                emit_expr(&arguments[0], names),
                emit_expr(&arguments[1], names)
            ),
        },
        hir::BuiltinCallKind::IsSome => format!("{}.Kind == \"some\"", emit_expr(&arguments[0], names)),
        hir::BuiltinCallKind::IsNone => format!("{}.Kind == \"none\"", emit_expr(&arguments[0], names)),
        hir::BuiltinCallKind::ValueOr => format!(
            "crustValueOr({}, {})",
            emit_expr(&arguments[0], names),
            emit_expr(&arguments[1], names)
        ),
        hir::BuiltinCallKind::IsOk => format!("{}.Kind == \"ok\"", emit_expr(&arguments[0], names)),
        hir::BuiltinCallKind::IsError => format!("{}.Kind == \"error\"", emit_expr(&arguments[0], names)),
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
        hir::BinaryOp::And => "&&",
        hir::BinaryOp::Or => "||",
    }
}

fn emit_type(ty: &Type, names: &NameRegistry) -> String {
    match ty {
        Type::Integer => String::from("int"),
        Type::Decimal => String::from("float64"),
        Type::Boolean => String::from("bool"),
        Type::Text => String::from("string"),
        Type::Nothing => String::new(),
        Type::Function(parameters, return_type) => {
            let params = parameters
                .iter()
                .enumerate()
                .map(|(index, parameter)| format!("arg{index} {}", emit_type(parameter, names)))
                .collect::<Vec<_>>()
                .join(", ");
            let return_type = emit_type(return_type, names);
            if return_type.is_empty() {
                format!("func({params})")
            } else {
                format!("func({params}) {return_type}")
            }
        }
        Type::Pair(first, second) => {
            format!("CrustPair[{}, {}]", emit_type(first, names), emit_type(second, names))
        }
        Type::Named(name) => names.type_name(name),
        Type::Applied(name, arguments) => format!(
            "{}[{}]",
            names.type_name(name),
            arguments
                .iter()
                .map(|argument| emit_type(argument, names))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Type::TypeParam(name) => name.clone(),
        Type::Task(inner) => emit_type(inner, names),
        Type::List(item) => format!("[]{}", emit_type(item, names)),
        Type::Map(key, value) => format!("map[{}]{}", emit_type(key, names), emit_type(value, names)),
        Type::Optional(inner) => format!("CrustOption[{}]", emit_type(inner, names)),
        Type::Result(ok, error) => {
            format!("CrustResult[{}, {}]", emit_type(ok, names), emit_type(error, names))
        }
    }
}

fn emit_slice_type(ty: &Type, names: &NameRegistry) -> String {
    match ty {
        Type::List(_) => emit_type(ty, names),
        _ => unreachable!("expected list type"),
    }
}

fn emit_map_type(ty: &Type, names: &NameRegistry) -> String {
    match ty {
        Type::Map(_, _) => emit_type(ty, names),
        _ => unreachable!("expected map type"),
    }
}

fn emit_inner_optional_type(ty: &Type, names: &NameRegistry) -> String {
    match ty {
        Type::Optional(inner) => emit_type(inner, names),
        _ => unreachable!("expected optional type"),
    }
}

fn emit_result_ok_type(ty: &Type, names: &NameRegistry) -> String {
    match ty {
        Type::Result(ok, _) => emit_type(ok, names),
        _ => unreachable!("expected result type"),
    }
}

fn emit_result_error_type(ty: &Type, names: &NameRegistry) -> String {
    match ty {
        Type::Result(_, error) => emit_type(error, names),
        _ => unreachable!("expected result type"),
    }
}

fn emit_package_name(module: &hir::Module) -> String {
    module
        .name
        .as_deref()
        .and_then(|name| name.split('.').next_back())
        .map(sanitize_go_identifier)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| String::from("main"))
}

fn emit_enum_variant_name(type_name: &str, variant_name: &str) -> String {
    format!("{type_name}{}", to_pascal_case(variant_name))
}

fn emit_go_decl_type_params(type_params: &[String]) -> String {
    if type_params.is_empty() {
        String::new()
    } else {
        format!(
            "[{}]",
            type_params
                .iter()
                .map(|type_param| format!("{type_param} any"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

fn emit_tagged_variant_field_name(variant_name: &str) -> String {
    to_pascal_case(variant_name)
}

fn sanitize_go_identifier(input: &str) -> String {
    let mut out = String::new();
    for character in input.chars() {
        if character.is_ascii_alphanumeric() || character == '_' {
            out.push(character);
        }
    }
    out
}

fn to_pascal_case(input: &str) -> String {
    let mut out = String::new();
    let mut uppercase_next = true;
    for character in input.chars() {
        if character == '_' || character == '-' {
            uppercase_next = true;
            continue;
        }

        if uppercase_next {
            out.extend(character.to_uppercase());
            uppercase_next = false;
        } else {
            out.push(character);
        }
    }
    out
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

fn module_uses_pair(module: &hir::Module) -> bool {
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
        .any(type_uses_pair)
}

fn type_uses_option(ty: &Type) -> bool {
    match ty {
        Type::Optional(_) => true,
        Type::Applied(_, arguments) => arguments.iter().any(type_uses_option),
        Type::List(inner) => type_uses_option(inner),
        Type::Pair(first, second) => type_uses_option(first) || type_uses_option(second),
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
        Type::Pair(first, second) => type_uses_result(first) || type_uses_result(second),
        Type::Map(key, value) => type_uses_result(key) || type_uses_result(value),
        Type::Optional(inner) => type_uses_result(inner),
        _ => false,
    }
}

fn type_uses_pair(ty: &Type) -> bool {
    match ty {
        Type::Pair(_, _) => true,
        Type::Function(parameters, return_type) => {
            parameters.iter().any(type_uses_pair) || type_uses_pair(return_type)
        }
        Type::Applied(_, arguments) => arguments.iter().any(type_uses_pair),
        Type::Task(inner) | Type::List(inner) | Type::Optional(inner) => type_uses_pair(inner),
        Type::Map(key, value) | Type::Result(key, value) => {
            type_uses_pair(key) || type_uses_pair(value)
        }
        _ => false,
    }
}

fn module_uses_indexing(module: &hir::Module) -> bool {
    module.functions.iter().any(|function| block_uses_indexing(&function.body))
}

fn module_uses_safe_get(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::Get))
}

fn module_uses_append(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::Append))
}

fn module_uses_value_or(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::ValueOr))
}

fn module_uses_to_text(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::ToText))
}

fn module_uses_to_json(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::ToJson))
}

fn module_uses_send_http(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::SendHttp))
}

fn module_uses_read_text_file(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::ReadTextFile))
}

fn module_uses_strings_package(module: &hir::Module) -> bool {
    module_uses_text_contains(module)
        || module
            .functions
            .iter()
            .any(|function| {
                block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::StartsWith)
                    || block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::EndsWith)
                    || block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::Trim)
                    || block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::Join)
                    || block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::Uppercase)
                    || block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::Lowercase)
                    || block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::Split)
                    || block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::ReplaceAll)
            })
}

fn module_uses_time_package(module: &hir::Module) -> bool {
    module.functions.iter().any(|function| {
        block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::CurrentUnixSeconds)
            || block_uses_builtin_kind(
                &function.body,
                hir::BuiltinCallKind::CurrentUnixMilliseconds,
            )
    })
}

fn module_uses_text_contains(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_typed_builtin(&function.body, hir::BuiltinCallKind::Contains, |ty| matches!(ty, Type::Text)))
}

fn module_uses_list_contains(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_typed_builtin(&function.body, hir::BuiltinCallKind::Contains, |ty| matches!(ty, Type::List(_))))
}

fn module_uses_map_contains(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_typed_builtin(&function.body, hir::BuiltinCallKind::Contains, |ty| matches!(ty, Type::Map(_, _))))
}

fn module_uses_transform(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::Transform))
}

fn module_uses_filter(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::Filter))
}

fn module_uses_numeric_helpers(module: &hir::Module) -> bool {
    module.functions.iter().any(|function| {
        block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::Absolute)
            || block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::Minimum)
            || block_uses_builtin_kind(&function.body, hir::BuiltinCallKind::Maximum)
    })
}

fn block_uses_indexing(block: &hir::Block) -> bool {
    block.statements.iter().any(stmt_uses_indexing)
}

fn block_uses_builtin_kind(block: &hir::Block, kind: hir::BuiltinCallKind) -> bool {
    block.statements.iter().any(|statement| stmt_uses_builtin_kind(statement, &kind))
}

fn block_uses_typed_builtin(
    block: &hir::Block,
    kind: hir::BuiltinCallKind,
    predicate: impl Fn(&Type) -> bool + Copy,
) -> bool {
    block
        .statements
        .iter()
        .any(|statement| stmt_uses_typed_builtin(statement, &kind, predicate))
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

fn emit_match_stmt(
    subject: &hir::Expr,
    arms: &[hir::MatchArm],
    names: &NameRegistry,
    depth: usize,
) -> String {
    let indent = "    ".repeat(depth);
    let subject_expr = emit_expr(subject, names);
    let mut out = String::new();
    for (index, arm) in arms.iter().enumerate() {
        let (condition, binding) = emit_match_condition(&subject_expr, &arm.pattern);
        if index == 0 {
            out.push_str(&format!("{indent}if {} {{\n", condition));
        } else {
            out.push_str(&format!(" else if {} {{\n", condition));
        }
        if let Some((binding_name, binding_value)) = binding {
            out.push_str(&format!("{indent}    {binding_name} := {binding_value}\n"));
        }
        out.push_str(&emit_block(&arm.body, names, depth + 1));
        out.push_str(&format!("{indent}}}"));
        if index + 1 == arms.len() {
            out.push_str(" else {\n");
            out.push_str(&format!("{indent}    panic(\"unreachable match\")\n"));
            out.push_str(&format!("{indent}}}\n"));
        }
    }
    out
}

fn emit_match_condition(
    subject_expr: &str,
    pattern: &hir::MatchPattern,
) -> (String, Option<(String, String)>) {
    match &pattern.kind {
        hir::MatchPatternKind::Wildcard => (String::from("true"), None),
        hir::MatchPatternKind::Integer(value) => (format!("{subject_expr} == {value}"), None),
        hir::MatchPatternKind::Decimal(value) => (format!("{subject_expr} == {value}"), None),
        hir::MatchPatternKind::Boolean(value) => (format!("{subject_expr} == {value}"), None),
        hir::MatchPatternKind::Text(value) => (format!("{subject_expr} == {value:?}"), None),
        hir::MatchPatternKind::Some(binding) => (
            format!("{subject_expr}.Kind == \"some\""),
            binding
                .as_ref()
                .map(|binding| (binding.clone(), format!("{subject_expr}.Value"))),
        ),
        hir::MatchPatternKind::None => (format!("{subject_expr}.Kind == \"none\""), None),
        hir::MatchPatternKind::Ok(binding) => (
            format!("{subject_expr}.Kind == \"ok\""),
            binding
                .as_ref()
                .map(|binding| (binding.clone(), format!("{subject_expr}.Ok"))),
        ),
        hir::MatchPatternKind::Error(binding) => (
            format!("{subject_expr}.Kind == \"error\""),
            binding
                .as_ref()
                .map(|binding| (binding.clone(), format!("{subject_expr}.Error"))),
        ),
        hir::MatchPatternKind::Variant {
            variant_name,
            binding,
            payload_type,
            ..
        } => (
            format!("{subject_expr}.Kind == {:?}", variant_name),
            if payload_type.is_some() {
                binding.as_ref().map(|binding| {
                    (
                        binding.clone(),
                        format!("{subject_expr}.{}", emit_tagged_variant_field_name(variant_name)),
                    )
                })
            } else {
                None
            },
        ),
    }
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
                || block_uses_builtin_kind(then_block, kind.clone())
                || else_block
                    .as_ref()
                    .is_some_and(|block| block_uses_builtin_kind(block, kind.clone()))
        }
        hir::Stmt::While { condition, body, .. } => {
            expr_uses_builtin_kind(condition, kind) || block_uses_builtin_kind(body, kind.clone())
        }
        hir::Stmt::ForEach { iterable, body, .. } => {
            expr_uses_builtin_kind(iterable, kind) || block_uses_builtin_kind(body, kind.clone())
        }
        hir::Stmt::Return { value, .. } => {
            value.as_ref().is_some_and(|value| expr_uses_builtin_kind(value, kind))
        }
        hir::Stmt::Match { subject, arms, .. } => {
            expr_uses_builtin_kind(subject, kind)
                || arms.iter().any(|arm| block_uses_builtin_kind(&arm.body, kind.clone()))
        }
        hir::Stmt::Expr { expr, .. } => expr_uses_builtin_kind(expr, kind),
    }
}

fn stmt_uses_typed_builtin(
    statement: &hir::Stmt,
    kind: &hir::BuiltinCallKind,
    predicate: impl Fn(&Type) -> bool + Copy,
) -> bool {
    match statement {
        hir::Stmt::Let { value, .. } => expr_uses_typed_builtin(value, kind, predicate),
        hir::Stmt::Set { value, .. } => expr_uses_typed_builtin(value, kind, predicate),
        hir::Stmt::SetCollection {
            collection,
            index,
            value,
            ..
        } => {
            expr_uses_typed_builtin(collection, kind, predicate)
                || expr_uses_typed_builtin(index, kind, predicate)
                || expr_uses_typed_builtin(value, kind, predicate)
        }
        hir::Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expr_uses_typed_builtin(condition, kind, predicate)
                || block_uses_typed_builtin(then_block, kind.clone(), predicate)
                || else_block
                    .as_ref()
                    .is_some_and(|block| block_uses_typed_builtin(block, kind.clone(), predicate))
        }
        hir::Stmt::While { condition, body, .. } => {
            expr_uses_typed_builtin(condition, kind, predicate)
                || block_uses_typed_builtin(body, kind.clone(), predicate)
        }
        hir::Stmt::ForEach { iterable, body, .. } => {
            expr_uses_typed_builtin(iterable, kind, predicate)
                || block_uses_typed_builtin(body, kind.clone(), predicate)
        }
        hir::Stmt::Return { value, .. } => value
            .as_ref()
            .is_some_and(|value| expr_uses_typed_builtin(value, kind, predicate)),
        hir::Stmt::Match { subject, arms, .. } => {
            expr_uses_typed_builtin(subject, kind, predicate)
                || arms
                    .iter()
                    .any(|arm| block_uses_typed_builtin(&arm.body, kind.clone(), predicate))
        }
        hir::Stmt::Expr { expr, .. } => expr_uses_typed_builtin(expr, kind, predicate),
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

fn expr_uses_builtin_kind(expr: &hir::Expr, kind: &hir::BuiltinCallKind) -> bool {
    match &expr.kind {
        hir::ExprKind::BuiltinCall {
            kind: expr_kind,
            arguments,
        } => expr_kind == kind || arguments.iter().any(|arg| expr_uses_builtin_kind(arg, kind)),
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
                || arguments.iter().any(|arg| expr_uses_builtin_kind(arg, kind))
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

fn expr_uses_typed_builtin(
    expr: &hir::Expr,
    kind: &hir::BuiltinCallKind,
    predicate: impl Fn(&Type) -> bool + Copy,
) -> bool {
    match &expr.kind {
        hir::ExprKind::BuiltinCall {
            kind: expr_kind,
            arguments,
        } => {
            (expr_kind == kind && predicate(&arguments[0].ty))
                || arguments
                    .iter()
                    .any(|arg| expr_uses_typed_builtin(arg, kind, predicate))
        }
        hir::ExprKind::List(items) => items.iter().any(|item| expr_uses_typed_builtin(item, kind, predicate)),
        hir::ExprKind::Map(entries) => entries.iter().any(|entry| {
            expr_uses_typed_builtin(&entry.key, kind, predicate)
                || expr_uses_typed_builtin(&entry.value, kind, predicate)
        }),
        hir::ExprKind::Pair { first, second } => {
            expr_uses_typed_builtin(first, kind, predicate)
                || expr_uses_typed_builtin(second, kind, predicate)
        }
        hir::ExprKind::Lambda { body, .. } => expr_uses_typed_builtin(body, kind, predicate),
        hir::ExprKind::Call { callee, arguments, .. } => {
            expr_uses_typed_builtin(callee, kind, predicate)
                || arguments
                    .iter()
                    .any(|arg| expr_uses_typed_builtin(arg, kind, predicate))
        }
        hir::ExprKind::Wait { expr } => expr_uses_typed_builtin(expr, kind, predicate),
        hir::ExprKind::Member { base, .. } => expr_uses_typed_builtin(base, kind, predicate),
        hir::ExprKind::Index { base, index } => {
            expr_uses_typed_builtin(base, kind, predicate)
                || expr_uses_typed_builtin(index, kind, predicate)
        }
        hir::ExprKind::Unary { expr, .. } => expr_uses_typed_builtin(expr, kind, predicate),
        hir::ExprKind::Binary { left, right, .. } => {
            expr_uses_typed_builtin(left, kind, predicate)
                || expr_uses_typed_builtin(right, kind, predicate)
        }
        hir::ExprKind::RecordLiteral { fields, .. } => fields
            .iter()
            .any(|field| expr_uses_typed_builtin(&field.value, kind, predicate)),
        hir::ExprKind::Some(value)
        | hir::ExprKind::Ok(value)
        | hir::ExprKind::Error(value) => expr_uses_typed_builtin(value, kind, predicate),
        hir::ExprKind::Integer(_)
        | hir::ExprKind::Decimal(_)
        | hir::ExprKind::Boolean(_)
        | hir::ExprKind::Text(_)
        | hir::ExprKind::Name(_)
        | hir::ExprKind::EnumValue { .. }
        | hir::ExprKind::None => false,
    }
}

struct NameRegistry {
    types: HashMap<String, String>,
    functions: HashMap<String, String>,
}

impl NameRegistry {
    fn from_module(module: &hir::Module) -> Self {
        let mut types = HashMap::new();
        let mut functions = HashMap::new();

        for record in &module.records {
            types.insert(
                record.name.clone(),
                choose_go_decl_name(&record.name, record.exported),
            );
        }

        for enm in &module.enums {
            types.insert(enm.name.clone(), choose_go_decl_name(&enm.name, enm.exported));
        }

        for function in &module.functions {
            functions.insert(
                function.name.clone(),
                choose_go_decl_name(&function.name, function.exported),
            );
        }

        Self { types, functions }
    }

    fn type_name(&self, source_name: &str) -> String {
        self.types
            .get(source_name)
            .cloned()
            .unwrap_or_else(|| source_name.to_string())
    }

    fn function_name(&self, source_name: &str) -> String {
        self.functions
            .get(source_name)
            .cloned()
            .unwrap_or_else(|| source_name.to_string())
    }

    fn value_name(&self, source_name: &str) -> String {
        self.functions
            .get(source_name)
            .cloned()
            .unwrap_or_else(|| source_name.to_string())
    }
}

fn choose_go_decl_name(name: &str, exported: bool) -> String {
    if exported {
        to_pascal_case(name)
    } else {
        name.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::emit_module;
    use crustacean_lowering::lower_program;
    use crustacean_parser::parse_source;
    use crustacean_source::SourceFile;

    #[test]
    fn emits_go_for_enums_and_results() {
        let source = SourceFile::new(
            "test.crs",
            r#"
module examples.status

export define orderStatus as enum with
    pending
    paid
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
        assert!(emitted.contains("package status"));
        assert!(emitted.contains("type OrderStatus string"));
        assert!(emitted.contains("OrderStatusPaid OrderStatus = \"paid\""));
        assert!(emitted.contains("func NormalizeStatus(wasPaid bool) OrderStatus {"));
    }

    #[test]
    fn emits_go_helpers_for_collections() {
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
        assert!(emitted.contains("func crustGetList[T any](value []T, index int) T {"));
        assert!(emitted.contains("func crustGetMap[K comparable, V any](value map[K]V, key K) V {"));
        assert!(emitted.contains("var numbers []int = []int{1, 2, 3}"));
        assert!(emitted.contains("return crustGetMap(scores, name)"));
    }
}
