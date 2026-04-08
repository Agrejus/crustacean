use crustacean_hir as hir;
use crustacean_types::Type;

pub fn emit_module(module: &hir::Module) -> String {
    let mut out = String::new();

    out.push_str("using System;\nusing System.Collections.Generic;\n");
    if module_uses_async_or_task(module) {
        out.push_str("using System.Threading.Tasks;\n");
    }
    if module_uses_to_json(module) {
        out.push_str("using System.Linq;\nusing System.Text.Json;\n");
    }
    if module_uses_send_http(module) {
        out.push_str("using System.Net.Http;\n");
    }
    if module_uses_read_text_file(module) {
        out.push_str("using System.IO;\n");
    }
    out.push('\n');

    if let Some(name) = &module.name {
        out.push_str(&format!("namespace {};\n\n", emit_namespace(name)));
    }

    if module_uses_option(module) || module_uses_safe_get(module) {
        out.push_str(
            "public readonly record struct CrustOption<T>(string Kind, T? Value)\n{\n    public static CrustOption<T> Some(T value) => new(\"some\", value);\n    public static CrustOption<T> None() => new(\"none\", default);\n}\n\n",
        );
    }

    if module_uses_result(module) {
        out.push_str(
            "public readonly record struct CrustResult<TOk, TError>(string Kind, TOk? Ok, TError? Error)\n{\n    public static CrustResult<TOk, TError> OkValue(TOk value) => new(\"ok\", value, default);\n    public static CrustResult<TOk, TError> ErrorValue(TError value) => new(\"error\", default, value);\n}\n\n",
        );
    }

    if module_uses_indexing(module) {
        out.push_str(
            "file static class CrustRuntime\n{\n    public static T CrustGetList<T>(IReadOnlyList<T> value, int index)\n    {\n        if (index < 0 || index >= value.Count)\n        {\n            throw new IndexOutOfRangeException(\"list index out of range\");\n        }\n\n        return value[index];\n    }\n\n    public static V CrustGetMap<K, V>(IReadOnlyDictionary<K, V> value, K key) where K : notnull\n    {\n        if (!value.TryGetValue(key, out var result))\n        {\n            throw new KeyNotFoundException(\"map key not found\");\n        }\n\n        return result;\n    }\n}\n\n",
        );
    }

    if module_uses_safe_get(module) {
        out.push_str(
            "file static class CrustSafeRuntime\n{\n    public static CrustOption<T> CrustGetListOptional<T>(IReadOnlyList<T> value, int index)\n    {\n        if (index < 0 || index >= value.Count)\n        {\n            return CrustOption<T>.None();\n        }\n\n        return CrustOption<T>.Some(value[index]);\n    }\n\n    public static CrustOption<V> CrustGetMapOptional<K, V>(IReadOnlyDictionary<K, V> value, K key) where K : notnull\n    {\n        if (!value.TryGetValue(key, out var result))\n        {\n            return CrustOption<V>.None();\n        }\n\n        return CrustOption<V>.Some(result);\n    }\n}\n\n",
        );
    }

    if module_uses_transform(module) || module_uses_filter(module) {
        out.push_str(
            "file static class CrustStdlib\n{\n    public static List<TOut> CrustTransform<TIn, TOut>(IReadOnlyList<TIn> value, Func<TIn, TOut> transform)\n    {\n        var result = new List<TOut>();\n        foreach (var item in value)\n        {\n            result.Add(transform(item));\n        }\n\n        return result;\n    }\n\n    public static List<T> CrustFilter<T>(IReadOnlyList<T> value, Func<T, bool> predicate)\n    {\n        var result = new List<T>();\n        foreach (var item in value)\n        {\n            if (predicate(item))\n            {\n                result.Add(item);\n            }\n        }\n\n        return result;\n    }\n}\n\n",
        );
    }

    if module_uses_to_json(module) {
        out.push_str(
            "file static class CrustJson\n{\n    public static string CrustJsonList<T>(IReadOnlyList<T> value, Func<T, string> serializeItem)\n    {\n        return \"[\" + string.Join(\",\", value.Select(serializeItem)) + \"]\";\n    }\n\n    public static string CrustJsonMap<T>(IReadOnlyDictionary<string, T> value, Func<T, string> serializeValue)\n    {\n        return \"{\" + string.Join(\",\", value.OrderBy(entry => entry.Key).Select(entry => JsonSerializer.Serialize(entry.Key) + \":\" + serializeValue(entry.Value))) + \"}\";\n    }\n}\n\n",
        );
    }

    if module_uses_send_http(module) {
        out.push_str(
            "file static class CrustHttp\n{\n    public static CrustResult<HttpResponse, string> CrustSendHttp(HttpClient Client, HttpRequest Request)\n    {\n        try\n        {\n            using var transport = new System.Net.Http.HttpClient { BaseAddress = new Uri(Client.BaseUrl) };\n            using var requestMessage = new HttpRequestMessage(new HttpMethod(Request.Method), Request.Path);\n            if (Request.Body.Length > 0)\n            {\n                requestMessage.Content = new StringContent(Request.Body);\n            }\n            foreach (var entry in Request.Headers)\n            {\n                if (!requestMessage.Headers.TryAddWithoutValidation(entry.Key, entry.Value))\n                {\n                    requestMessage.Content ??= new StringContent(string.Empty);\n                    requestMessage.Content.Headers.TryAddWithoutValidation(entry.Key, entry.Value);\n                }\n            }\n            using var response = transport.Send(requestMessage);\n            var body = response.Content.ReadAsStringAsync().GetAwaiter().GetResult();\n            var headers = new Dictionary<string, string>();\n            foreach (var entry in response.Headers)\n            {\n                headers[entry.Key] = string.Join(\",\", entry.Value);\n            }\n            foreach (var entry in response.Content.Headers)\n            {\n                headers[entry.Key] = string.Join(\",\", entry.Value);\n            }\n            return CrustResult<HttpResponse, string>.OkValue(new HttpResponse((int)response.StatusCode, headers, body));\n        }\n        catch (Exception error)\n        {\n            return CrustResult<HttpResponse, string>.ErrorValue(error.Message);\n        }\n    }\n}\n\n",
        );
    }
    if module_uses_read_text_file(module) {
        out.push_str(
            "file static class CrustFile\n{\n    public static CrustResult<string, string> CrustReadTextFile(FileSystem FileSystem, string FilePath)\n    {\n        try\n        {\n            var fullPath = Path.Combine(FileSystem.BasePath, FilePath);\n            return CrustResult<string, string>.OkValue(File.ReadAllText(fullPath));\n        }\n        catch (Exception error)\n        {\n            return CrustResult<string, string>.ErrorValue(error.Message);\n        }\n    }\n}\n\n",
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

    if !module.functions.is_empty() {
        out.push_str("public static class ModuleFunctions\n{\n");
        for function in &module.functions {
            out.push_str(&emit_function(function, 1));
            out.push('\n');
        }
        out.push_str("}\n");
    }

    out.trim_end().to_string()
}

fn emit_record(record: &hir::RecordDecl) -> String {
    let name = to_pascal_case(&record.name);
    if record.fields.is_empty() {
        return format!(
            "public sealed record {}{}();\n",
            name,
            emit_type_param_declaration(&record.type_params)
        );
    }

    let fields = record
        .fields
        .iter()
        .map(|field| format!("{} {}", emit_type(&field.ty), to_pascal_case(&field.name)))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "public sealed record {}{}({});\n",
        name,
        emit_type_param_declaration(&record.type_params),
        fields
    )
}

fn emit_enum(enm: &hir::EnumDecl) -> String {
    let name = to_pascal_case(&enm.name);
    if enm.variants.iter().any(|variant| variant.payload_type.is_some()) {
        let fields = enm
            .variants
            .iter()
            .filter_map(|variant| {
                variant.payload_type.as_ref().map(|payload_type| {
                    format!(
                        "{} {} = default!",
                        emit_type(payload_type),
                        emit_tagged_variant_member_name(&variant.name)
                    )
                })
            })
            .collect::<Vec<_>>()
            .join(", ");
        let field_list = if fields.is_empty() {
            String::from("string Kind")
        } else {
            format!("string Kind, {fields}")
        };
        let mut out = format!(
            "public sealed record {}{}({})\n{{\n",
            name,
            emit_type_param_declaration(&enm.type_params),
            field_list
        );
        for variant in &enm.variants {
            if let Some(payload_type) = &variant.payload_type {
                out.push_str(&format!(
                    "    public static {}{} {}({} value) => new({:?}, {}: value);\n",
                    name,
                    emit_type_param_use(&enm.type_params),
                    emit_variant_factory_name(&variant.name),
                    emit_type(payload_type),
                    variant.name,
                    emit_tagged_variant_member_name(&variant.name)
                ));
            } else {
                out.push_str(&format!(
                    "    public static {}{} {}() => new({:?});\n",
                    name,
                    emit_type_param_use(&enm.type_params),
                    emit_variant_factory_name(&variant.name),
                    variant.name
                ));
            }
        }
        out.push_str("}\n");
        return out;
    }

    let variants = enm
        .variants
        .iter()
        .map(|variant| format!("    {},\n", to_pascal_case(&variant.name)))
        .collect::<String>();
    format!("public enum {} \n{{\n{}}}\n", name, variants)
}

fn emit_function(function: &hir::FunctionDecl, depth: usize) -> String {
    let indent = "    ".repeat(depth);
    let async_modifier = if function.runs_asynchronously { "async " } else { "" };
    let parameters = function
        .parameters
        .iter()
        .map(|param| format!("{} {}", emit_type(&param.ty), to_pascal_case(&param.name)))
        .collect::<Vec<_>>()
        .join(", ");

    let return_type = if function.runs_asynchronously {
        match &function.return_type {
            Type::Nothing => String::from("Task"),
            other => format!("Task<{}>", emit_type(other)),
        }
    } else {
        emit_type(&function.return_type)
    };

    let mut out = format!(
        "{indent}public static {async_modifier}{} {}{}({})\n{indent}{{\n",
        return_type,
        to_pascal_case(&function.name),
        emit_type_param_declaration(&function.type_params),
        parameters
    );
    out.push_str(&emit_block(&function.body, depth + 1));
    out.push_str(&format!("{indent}}}\n"));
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
            name, ty, value, ..
        } => format!(
            "{indent}var {} = {};\n",
            to_pascal_case(name),
            emit_typed_initializer(ty, value)
        ),
        hir::Stmt::Set { name, value, .. } => {
            format!("{indent}{} = {};\n", to_pascal_case(name), emit_expr(value))
        }
        hir::Stmt::SetCollection {
            collection,
            index,
            value,
            ..
        } => format!(
            "{indent}{}[{}] = {};\n",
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
            let mut out = format!("{indent}if ({})\n{indent}{{\n", emit_expr(condition));
            out.push_str(&emit_block(then_block, depth + 1));
            out.push_str(&format!("{indent}}}"));
            if let Some(else_block) = else_block {
                out.push_str("\n");
                out.push_str(&format!("{indent}else\n{indent}{{\n"));
                out.push_str(&emit_block(else_block, depth + 1));
                out.push_str(&format!("{indent}}}\n"));
            } else {
                out.push('\n');
            }
            out
        }
        hir::Stmt::While { condition, body, .. } => {
            let mut out = format!("{indent}while ({})\n{indent}{{\n", emit_expr(condition));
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
                "{indent}foreach (var {} in {})\n{indent}{{\n",
                to_pascal_case(item_name),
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
        hir::Stmt::Match { subject, arms, .. } => emit_match_stmt(subject, arms, depth),
        hir::Stmt::Expr { expr, .. } => format!("{indent}{};\n", emit_expr(expr)),
    }
}

fn emit_typed_initializer(ty: &Type, expr: &hir::Expr) -> String {
    match ty {
        Type::List(_) => format!("new {} {{ {} }}", emit_type(ty), emit_list_items(expr)),
        Type::Map(_, _) => format!("new {} {{ {} }}", emit_type(ty), emit_map_items(expr)),
        _ => emit_expr(expr),
    }
}

fn emit_list_items(expr: &hir::Expr) -> String {
    match &expr.kind {
        hir::ExprKind::List(items) => items.iter().map(emit_expr).collect::<Vec<_>>().join(", "),
        _ => emit_expr(expr),
    }
}

fn emit_map_items(expr: &hir::Expr) -> String {
    match &expr.kind {
        hir::ExprKind::Map(entries) => entries
            .iter()
            .map(|entry| format!("{{ {}, {} }}", emit_expr(&entry.key), emit_expr(&entry.value)))
            .collect::<Vec<_>>()
            .join(", "),
        _ => emit_expr(expr),
    }
}

fn emit_expr(expr: &hir::Expr) -> String {
    match &expr.kind {
        hir::ExprKind::Integer(value) => value.to_string(),
        hir::ExprKind::Decimal(value) => value.clone(),
        hir::ExprKind::Boolean(value) => value.to_string().to_lowercase(),
        hir::ExprKind::Text(value) => format!("{value:?}"),
        hir::ExprKind::Name(name) => to_pascal_case(name),
        hir::ExprKind::List(items) => format!(
            "new {} {{ {} }}",
            emit_type(&expr.ty),
            items.iter().map(emit_expr).collect::<Vec<_>>().join(", ")
        ),
        hir::ExprKind::Map(entries) => format!(
            "new {} {{ {} }}",
            emit_type(&expr.ty),
            entries
                .iter()
                .map(|entry| format!("{{ {}, {} }}", emit_expr(&entry.key), emit_expr(&entry.value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        hir::ExprKind::Pair { first, second } => {
            format!("({}, {})", emit_expr(first), emit_expr(second))
        }
        hir::ExprKind::Lambda {
            parameters, body, ..
        } => format!(
            "(({}) => {})",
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
                    Some(payload) => format!(
                        "{}.{}({})",
                        to_pascal_case(enum_name),
                        emit_variant_factory_name(variant_name),
                        emit_expr(payload)
                    ),
                    None => format!(
                        "{}.{}()",
                        to_pascal_case(enum_name),
                        emit_variant_factory_name(variant_name)
                    ),
                }
            } else {
                format!("{}.{}", to_pascal_case(enum_name), to_pascal_case(variant_name))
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
            Type::Pair(_, _) if member == "first" => format!("{}.Item1", emit_expr(base)),
            Type::Pair(_, _) if member == "second" => format!("{}.Item2", emit_expr(base)),
            _ => format!("{}.{}", emit_expr(base), to_pascal_case(member)),
        },
        hir::ExprKind::Index { base, index } => match &base.ty {
            Type::Map(_, _) => format!("CrustRuntime.CrustGetMap({}, {})", emit_expr(base), emit_expr(index)),
            Type::List(_) => format!("CrustRuntime.CrustGetList({}, {})", emit_expr(base), emit_expr(index)),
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
        hir::ExprKind::RecordLiteral { type_name, fields, .. } => format!(
            "new {}({})",
            to_pascal_case(type_name),
            fields
                .iter()
                .map(|field| emit_expr(&field.value))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        hir::ExprKind::Some(value) => format!(
            "CrustOption<{}>.Some({})",
            emit_inner_optional_type(&expr.ty),
            emit_expr(value)
        ),
        hir::ExprKind::None => format!(
            "CrustOption<{}>.None()",
            emit_inner_optional_type(&expr.ty)
        ),
        hir::ExprKind::Ok(value) => format!(
            "CrustResult<{}, {}>.OkValue({})",
            emit_result_ok_type(&expr.ty),
            emit_result_error_type(&expr.ty),
            emit_expr(value)
        ),
        hir::ExprKind::Error(value) => format!(
            "CrustResult<{}, {}>.ErrorValue({})",
            emit_result_ok_type(&expr.ty),
            emit_result_error_type(&expr.ty),
            emit_expr(value)
        ),
    }
}

fn emit_builtin_call(kind: &hir::BuiltinCallKind, arguments: &[hir::Expr]) -> String {
    match kind {
        hir::BuiltinCallKind::Length => match arguments[0].ty {
            Type::Text => format!("{}.Length", emit_expr(&arguments[0])),
            _ => format!("{}.Count", emit_expr(&arguments[0])),
        },
        hir::BuiltinCallKind::Contains => match arguments[0].ty {
            Type::Text => format!("{}.Contains({})", emit_expr(&arguments[0]), emit_expr(&arguments[1])),
            Type::Map(_, _) => format!("{}.ContainsKey({})", emit_expr(&arguments[0]), emit_expr(&arguments[1])),
            _ => format!("{}.Contains({})", emit_expr(&arguments[0]), emit_expr(&arguments[1])),
        },
        hir::BuiltinCallKind::Append => format!(
            "new List<{}>({}) {{ {} }}",
            emit_inner_list_type(&arguments[0].ty),
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::ToText => format!("{}.ToString()", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::ToJson => emit_json_expr(&arguments[0]),
        hir::BuiltinCallKind::SendHttp => format!(
            "CrustHttp.CrustSendHttp({}, {})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::ReadTextFile => format!(
            "CrustFile.CrustReadTextFile({}, {})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::StartsWith => {
            format!("{}.StartsWith({})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::EndsWith => {
            format!("{}.EndsWith({})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Trim => format!("{}.Trim()", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Join => {
            format!("string.Join({}, {})", emit_expr(&arguments[1]), emit_expr(&arguments[0]))
        }
        hir::BuiltinCallKind::Uppercase => format!("{}.ToUpperInvariant()", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Lowercase => format!("{}.ToLowerInvariant()", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Split => format!(
            "new List<string>({}.Split({}, StringSplitOptions.None))",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::ReplaceAll => format!(
            "{}.Replace({}, {})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1]),
            emit_expr(&arguments[2])
        ),
        hir::BuiltinCallKind::CurrentUnixSeconds => {
            String::from("DateTimeOffset.UtcNow.ToUnixTimeSeconds()")
        }
        hir::BuiltinCallKind::CurrentUnixMilliseconds => {
            String::from("DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()")
        }
        hir::BuiltinCallKind::Absolute => format!("Math.Abs({})", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Minimum => {
            format!("Math.Min({}, {})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Maximum => {
            format!("Math.Max({}, {})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Transform => {
            format!("CrustStdlib.CrustTransform({}, {})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Filter => {
            format!("CrustStdlib.CrustFilter({}, {})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Get => match arguments[0].ty {
            Type::Map(_, _) => format!(
                "CrustSafeRuntime.CrustGetMapOptional({}, {})",
                emit_expr(&arguments[0]),
                emit_expr(&arguments[1])
            ),
            _ => format!(
                "CrustSafeRuntime.CrustGetListOptional({}, {})",
                emit_expr(&arguments[0]),
                emit_expr(&arguments[1])
            ),
        },
        hir::BuiltinCallKind::IsSome => format!("{}.Kind == \"some\"", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::IsNone => format!("{}.Kind == \"none\"", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::ValueOr => format!(
            "({0}.Kind == \"some\" ? {0}.Value! : {1})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::IsOk => format!("{}.Kind == \"ok\"", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::IsError => format!("{}.Kind == \"error\"", emit_expr(&arguments[0])),
    }
}

fn emit_json_expr(expr: &hir::Expr) -> String {
    let value = emit_expr(expr);
    emit_json_value(&value, &expr.ty)
}

fn emit_json_value(value: &str, ty: &Type) -> String {
    match ty {
        Type::Integer | Type::Decimal | Type::Boolean | Type::Text => {
            format!("JsonSerializer.Serialize({value})")
        }
        Type::List(item) => {
            let item_json = emit_json_value("item", item);
            format!("CrustJson.CrustJsonList({value}, item => {item_json})")
        }
        Type::Map(key, item) if key.as_ref() == &Type::Text => {
            let item_json = emit_json_value("entryValue", item);
            format!("CrustJson.CrustJsonMap({value}, entryValue => {item_json})")
        }
        _ => unreachable!("unsupported type for JSON emission: {}", ty.display_name()),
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

fn emit_type(ty: &Type) -> String {
    match ty {
        Type::Integer => String::from("int"),
        Type::Decimal => String::from("double"),
        Type::Boolean => String::from("bool"),
        Type::Text => String::from("string"),
        Type::Nothing => String::from("void"),
        Type::Function(parameters, return_type) => {
            if matches!(return_type.as_ref(), Type::Nothing) {
                format!(
                    "Action<{}>",
                    parameters.iter().map(emit_type).collect::<Vec<_>>().join(", ")
                )
            } else {
                let mut items = parameters.iter().map(emit_type).collect::<Vec<_>>();
                items.push(emit_type(return_type));
                format!("Func<{}>", items.join(", "))
            }
        }
        Type::Pair(first, second) => format!("({}, {})", emit_type(first), emit_type(second)),
        Type::Named(name) => to_pascal_case(name),
        Type::Applied(name, arguments) => format!(
            "{}<{}>",
            to_pascal_case(name),
            arguments.iter().map(emit_type).collect::<Vec<_>>().join(", ")
        ),
        Type::TypeParam(name) => name.clone(),
        Type::Task(inner) => match inner.as_ref() {
            Type::Nothing => String::from("Task"),
            other => format!("Task<{}>", emit_type(other)),
        },
        Type::List(item) => format!("List<{}>", emit_type(item)),
        Type::Map(key, value) => format!("Dictionary<{}, {}>", emit_type(key), emit_type(value)),
        Type::Optional(inner) => format!("CrustOption<{}>", emit_type(inner)),
        Type::Result(ok, error) => format!("CrustResult<{}, {}>", emit_type(ok), emit_type(error)),
    }
}

fn emit_namespace(module_name: &str) -> String {
    module_name
        .split('.')
        .map(to_pascal_case)
        .collect::<Vec<_>>()
        .join(".")
}

fn module_uses_async_or_task(module: &hir::Module) -> bool {
    module.functions.iter().any(|function| {
        function.runs_asynchronously
            || type_uses_task(&function.return_type)
            || function.parameters.iter().any(|param| type_uses_task(&param.ty))
    }) || module
        .records
        .iter()
        .flat_map(|record| record.fields.iter().map(|field| &field.ty))
        .any(type_uses_task)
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

fn emit_inner_optional_type(ty: &Type) -> String {
    match ty {
        Type::Optional(inner) => emit_type(inner),
        _ => unreachable!("expected optional type"),
    }
}

fn emit_result_ok_type(ty: &Type) -> String {
    match ty {
        Type::Result(ok, _) => emit_type(ok),
        _ => unreachable!("expected result type"),
    }
}

fn emit_result_error_type(ty: &Type) -> String {
    match ty {
        Type::Result(_, error) => emit_type(error),
        _ => unreachable!("expected result type"),
    }
}

fn emit_inner_list_type(ty: &Type) -> String {
    match ty {
        Type::List(inner) => emit_type(inner),
        _ => unreachable!("expected list type"),
    }
}

fn emit_type_param_declaration(type_params: &[String]) -> String {
    if type_params.is_empty() {
        String::new()
    } else {
        format!("<{}>", type_params.join(", "))
    }
}

fn emit_type_param_use(type_params: &[String]) -> String {
    emit_type_param_declaration(type_params)
}

fn emit_tagged_variant_member_name(variant_name: &str) -> String {
    to_pascal_case(variant_name)
}

fn emit_variant_factory_name(variant_name: &str) -> String {
    format!("From{}", to_pascal_case(variant_name))
}

fn emit_match_stmt(subject: &hir::Expr, arms: &[hir::MatchArm], depth: usize) -> String {
    let indent = "    ".repeat(depth);
    let subject_expr = emit_expr(subject);
    let mut out = String::new();
    for (index, arm) in arms.iter().enumerate() {
        let (condition, binding) = emit_match_condition(&subject_expr, &arm.pattern);
        out.push_str(&format!(
            "{indent}{} ({condition})\n{indent}{{\n",
            if index == 0 { "if" } else { "else if" }
        ));
        if let Some((binding_name, binding_value)) = binding {
            out.push_str(&format!("{indent}    var {} = {};\n", to_pascal_case(&binding_name), binding_value));
        }
        out.push_str(&emit_block(&arm.body, depth + 1));
        out.push_str(&format!("{indent}}}"));
        if index + 1 == arms.len() {
            out.push_str("\n");
            out.push_str(&format!("{indent}else\n{indent}{{\n"));
            out.push_str(&format!("{indent}    throw new InvalidOperationException(\"unreachable match\");\n"));
            out.push_str(&format!("{indent}}}\n"));
        } else {
            out.push('\n');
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
        hir::MatchPatternKind::Boolean(value) => (format!("{subject_expr} == {}", value.to_string().to_lowercase()), None),
        hir::MatchPatternKind::Text(value) => (format!("{subject_expr} == {value:?}"), None),
        hir::MatchPatternKind::Some(binding) => (
            format!("{subject_expr}.Kind == \"some\""),
            binding
                .as_ref()
                .map(|binding| (binding.clone(), format!("{subject_expr}.Value!"))),
        ),
        hir::MatchPatternKind::None => (format!("{subject_expr}.Kind == \"none\""), None),
        hir::MatchPatternKind::Ok(binding) => (
            format!("{subject_expr}.Kind == \"ok\""),
            binding
                .as_ref()
                .map(|binding| (binding.clone(), format!("{subject_expr}.Ok!"))),
        ),
        hir::MatchPatternKind::Error(binding) => (
            format!("{subject_expr}.Kind == \"error\""),
            binding
                .as_ref()
                .map(|binding| (binding.clone(), format!("{subject_expr}.Error!"))),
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
                        format!(
                            "{subject_expr}.{}",
                            emit_tagged_variant_member_name(variant_name)
                        ),
                    )
                })
            } else {
                None
            },
        ),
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

fn module_uses_indexing(module: &hir::Module) -> bool {
    module.functions.iter().any(|function| block_uses_indexing(&function.body))
}

fn module_uses_safe_get(module: &hir::Module) -> bool {
    module.functions.iter().any(|function| block_uses_safe_get(&function.body))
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

fn block_uses_indexing(block: &hir::Block) -> bool {
    block.statements.iter().any(stmt_uses_indexing)
}

fn block_uses_safe_get(block: &hir::Block) -> bool {
    block.statements.iter().any(stmt_uses_safe_get)
}

fn block_uses_builtin_kind(block: &hir::Block, kind: hir::BuiltinCallKind) -> bool {
    block.statements.iter().any(|statement| stmt_uses_builtin_kind(statement, &kind))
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

fn stmt_uses_builtin_kind(statement: &hir::Stmt, kind: &hir::BuiltinCallKind) -> bool {
    match statement {
        hir::Stmt::Let { value, .. } => expr_uses_builtin_kind(value, kind),
        hir::Stmt::Set { value, .. } => expr_uses_builtin_kind(value, kind),
        hir::Stmt::SetCollection {
            collection,
            index,
            value,
            ..
        } => expr_uses_builtin_kind(collection, kind)
            || expr_uses_builtin_kind(index, kind)
            || expr_uses_builtin_kind(value, kind),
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
        hir::Stmt::Return { value, .. } => value
            .as_ref()
            .is_some_and(|value| expr_uses_builtin_kind(value, kind)),
        hir::Stmt::Match { subject, arms, .. } => {
            expr_uses_builtin_kind(subject, kind)
                || arms
                    .iter()
                    .any(|arm| block_uses_builtin_kind(&arm.body, kind.clone()))
        }
        hir::Stmt::Expr { expr, .. } => expr_uses_builtin_kind(expr, kind),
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

fn to_pascal_case(input: &str) -> String {
    let mut out = String::new();
    let mut uppercase_next = true;
    for character in input.chars() {
        if character == '_' || character == '-' || character == '.' {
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

#[cfg(test)]
mod tests {
    use super::emit_module;
    use crustacean_lowering::lower_program;
    use crustacean_parser::parse_source;
    use crustacean_source::SourceFile;

    #[test]
    fn emits_csharp_enums_and_functions() {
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
        assert!(emitted.contains("namespace Examples.Status;"));
        assert!(emitted.contains("public enum OrderStatus"));
        assert!(emitted.contains("Paid,"));
        assert!(emitted.contains("public static OrderStatus NormalizeStatus(bool WasPaid)"));
        assert!(emitted.contains("return OrderStatus.Pending;"));
    }

    #[test]
    fn emits_csharp_checked_indexing_helpers() {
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
        assert!(emitted.contains("public static T CrustGetList<T>(IReadOnlyList<T> value, int index)"));
        assert!(emitted.contains("public static V CrustGetMap<K, V>(IReadOnlyDictionary<K, V> value, K key)"));
        assert!(emitted.contains("var Numbers = new List<int> { 1, 2, 3 };"));
        assert!(emitted.contains("return CrustRuntime.CrustGetMap(Scores, Name);"));
    }
}
