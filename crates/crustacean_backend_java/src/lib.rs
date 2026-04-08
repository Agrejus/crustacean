use crustacean_hir as hir;
use crustacean_types::Type;

pub fn emit_module(module: &hir::Module) -> String {
    let mut out = String::new();

    out.push_str("import java.util.*;\n\n");

    if let Some(name) = &module.name {
        out.push_str(&format!("package {};\n\n", emit_package_name(name)));
    }

    out.push_str("public final class CrustModule {\n");

    if module_uses_option(module) || module_uses_safe_get(module) {
        out.push_str(&indent_block(
            "public record CrustOption<T>(String kind, T value) {\n    public static <T> CrustOption<T> some(T value) {\n        return new CrustOption<>(\"some\", value);\n    }\n\n    public static <T> CrustOption<T> none() {\n        return new CrustOption<>(\"none\", null);\n    }\n}\n\n",
            1,
        ));
    }

    if module_uses_result(module) {
        out.push_str(&indent_block(
            "public record CrustResult<TOk, TError>(String kind, TOk ok, TError error) {\n    public static <TOk, TError> CrustResult<TOk, TError> okValue(TOk value) {\n        return new CrustResult<>(\"ok\", value, null);\n    }\n\n    public static <TOk, TError> CrustResult<TOk, TError> errorValue(TError value) {\n        return new CrustResult<>(\"error\", null, value);\n    }\n}\n\n",
            1,
        ));
    }

    if module_uses_pair(module) {
        out.push_str(&indent_block(
            "public record CrustPair<TFirst, TSecond>(TFirst first, TSecond second) {}\n\n",
            1,
        ));
    }

    if module_uses_indexing(module) {
        out.push_str(&indent_block(
            "private static final class CrustRuntime {\n    private static <T> T crustGetList(List<T> value, int index) {\n        if (index < 0 || index >= value.size()) {\n            throw new IndexOutOfBoundsException(\"list index out of range\");\n        }\n        return value.get(index);\n    }\n\n    private static <K, V> V crustGetMap(Map<K, V> value, K key) {\n        if (!value.containsKey(key)) {\n            throw new NoSuchElementException(\"map key not found\");\n        }\n        return value.get(key);\n    }\n}\n\n",
            1,
        ));
    }

    if module_uses_safe_get(module) {
        out.push_str(&indent_block(
            "private static final class CrustSafeRuntime {\n    private static <T> CrustOption<T> crustGetListOptional(List<T> value, int index) {\n        if (index < 0 || index >= value.size()) {\n            return CrustOption.none();\n        }\n        return CrustOption.some(value.get(index));\n    }\n\n    private static <K, V> CrustOption<V> crustGetMapOptional(Map<K, V> value, K key) {\n        if (!value.containsKey(key)) {\n            return CrustOption.none();\n        }\n        return CrustOption.some(value.get(key));\n    }\n}\n\n",
            1,
        ));
    }

    if module_uses_append(module) {
        out.push_str(&indent_block(
            "private static <T> ArrayList<T> crustAppend(List<T> value, T item) {\n    var result = new ArrayList<T>(value);\n    result.add(item);\n    return result;\n}\n\n",
            1,
        ));
    }

    if module_uses_transform(module) || module_uses_filter(module) {
        out.push_str(&indent_block(
            "private static <TIn, TOut> ArrayList<TOut> crustTransform(List<TIn> value, java.util.function.Function<TIn, TOut> transform) {\n    var result = new ArrayList<TOut>(value.size());\n    for (var item : value) {\n        result.add(transform.apply(item));\n    }\n    return result;\n}\n\nprivate static <T> ArrayList<T> crustFilter(List<T> value, java.util.function.Function<T, Boolean> predicate) {\n    var result = new ArrayList<T>();\n    for (var item : value) {\n        if (predicate.apply(item)) {\n            result.add(item);\n        }\n    }\n    return result;\n}\n\n",
            1,
        ));
    }

    if module_uses_to_json(module) {
        out.push_str(&indent_block(
            "private static String crustJsonText(String value) {\n    return \"\\\"\" + value\n        .replace(\"\\\\\", \"\\\\\\\\\")\n        .replace(\"\\\"\", \"\\\\\\\"\")\n        .replace(\"\\n\", \"\\\\n\")\n        .replace(\"\\r\", \"\\\\r\")\n        .replace(\"\\t\", \"\\\\t\")\n        .replace(\"\\b\", \"\\\\b\")\n        .replace(\"\\f\", \"\\\\f\") + \"\\\"\";\n}\n\nprivate static <T> String crustJsonList(List<T> value, java.util.function.Function<T, String> serializeItem) {\n    var parts = new ArrayList<String>(value.size());\n    for (var item : value) {\n        parts.add(serializeItem.apply(item));\n    }\n    return \"[\" + String.join(\",\", parts) + \"]\";\n}\n\nprivate static <T> String crustJsonMap(Map<String, T> value, java.util.function.Function<T, String> serializeValue) {\n    var keys = new ArrayList<String>(value.keySet());\n    Collections.sort(keys);\n    var parts = new ArrayList<String>(keys.size());\n    for (var key : keys) {\n        parts.add(crustJsonText(key) + \":\" + serializeValue.apply(value.get(key)));\n    }\n    return \"{\" + String.join(\",\", parts) + \"}\";\n}\n\n",
            1,
        ));
    }

    if module_uses_send_http(module) {
        out.push_str(&indent_block(
            "private static CrustResult<HttpResponse, String> crustSendHttp(HttpClient client, HttpRequest request) {\n    try {\n        var builder = java.net.http.HttpRequest.newBuilder()\n            .uri(java.net.URI.create(client.baseUrl() + request.path()));\n        request.headers().forEach(builder::header);\n        if (request.method().equals(\"GET\")) {\n            builder.GET();\n        } else if (request.method().equals(\"DELETE\")) {\n            builder.DELETE();\n        } else {\n            builder.method(request.method(), java.net.http.HttpRequest.BodyPublishers.ofString(request.body()));\n        }\n        var response = java.net.http.HttpClient.newHttpClient()\n            .send(builder.build(), java.net.http.HttpResponse.BodyHandlers.ofString());\n        var headers = new LinkedHashMap<String, String>();\n        response.headers().map().forEach((key, values) -> headers.put(key, String.join(\",\", values)));\n        return CrustResult.okValue(new HttpResponse(response.statusCode(), headers, response.body()));\n    } catch (Exception error) {\n        return CrustResult.errorValue(error.getMessage());\n    }\n}\n\n",
            1,
        ));
    }
    if module_uses_read_text_file(module) {
        out.push_str(&indent_block(
            "private static CrustResult<String, String> crustReadTextFile(FileSystem fileSystem, String filePath) {\n    try {\n        var fullPath = java.nio.file.Path.of(fileSystem.basePath(), filePath);\n        return CrustResult.okValue(java.nio.file.Files.readString(fullPath));\n    } catch (Exception error) {\n        return CrustResult.errorValue(error.getMessage());\n    }\n}\n\n",
            1,
        ));
    }

    for record in &module.records {
        out.push_str(&indent_block(&emit_record(record), 1));
        out.push('\n');
    }

    for enm in &module.enums {
        out.push_str(&indent_block(&emit_enum(enm), 1));
        out.push('\n');
    }

    for function in &module.functions {
        out.push_str(&emit_function(function, 1));
        out.push('\n');
    }

    out.push_str("}\n");
    out.trim_end().to_string()
}

fn emit_record(record: &hir::RecordDecl) -> String {
    let name = to_pascal_case(&record.name);
    let fields = record
        .fields
        .iter()
        .map(|field| format!("{} {}", emit_type(&field.ty), to_camel_case(&field.name)))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "public record {}{}({}) {{}}\n",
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
                        "{} {}",
                        emit_type(payload_type),
                        emit_tagged_variant_member_name(&variant.name)
                    )
                })
            })
            .collect::<Vec<_>>();
        let ctor_fields = if fields.is_empty() {
            String::from("String kind")
        } else {
            format!("String kind, {}", fields.join(", "))
        };
        let mut out = format!(
            "public record {}{}({}) {{\n",
            name,
            emit_type_param_declaration(&enm.type_params),
            ctor_fields
        );
        let payload_variants = enm
            .variants
            .iter()
            .filter(|variant| variant.payload_type.is_some())
            .collect::<Vec<_>>();
        for variant in &enm.variants {
            if let Some(payload_type) = &variant.payload_type {
                let args = payload_variants
                    .iter()
                    .map(|candidate| {
                        if candidate.name == variant.name {
                            String::from("value")
                        } else {
                            String::from("null")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                out.push_str(&format!(
                    "    public static {}{} {}({} value) {{\n        return new {}{}({:?}, {});\n    }}\n",
                    name,
                    emit_type_param_use(&enm.type_params),
                    emit_variant_factory_name(&variant.name),
                    emit_type(payload_type),
                    name,
                    if enm.type_params.is_empty() { String::new() } else { String::from("<>") },
                    variant.name,
                    args
                ));
            } else {
                let args = payload_variants
                    .iter()
                    .map(|_| String::from("null"))
                    .collect::<Vec<_>>()
                    .join(", ");
                let suffix = if args.is_empty() {
                    String::new()
                } else {
                    format!(", {args}")
                };
                out.push_str(&format!(
                    "    public static {}{} {}() {{\n        return new {}{}({:?}{});\n    }}\n",
                    name,
                    emit_type_param_use(&enm.type_params),
                    emit_variant_factory_name(&variant.name),
                    name,
                    if enm.type_params.is_empty() { String::new() } else { String::from("<>") },
                    variant.name,
                    suffix
                ));
            }
        }
        out.push_str("}\n");
        return out;
    }

    let variants = enm
        .variants
        .iter()
        .map(|variant| to_screaming_snake(&variant.name))
        .collect::<Vec<_>>()
        .join(", ");
    format!("public enum {} {{ {} }}\n", name, variants)
}

fn emit_function(function: &hir::FunctionDecl, depth: usize) -> String {
    let indent = "    ".repeat(depth);
    let parameters = function
        .parameters
        .iter()
        .map(|param| format!("{} {}", emit_type(&param.ty), to_camel_case(&param.name)))
        .collect::<Vec<_>>()
        .join(", ");

    let mut out = format!(
        "{indent}public static {}{} {}({}) {{\n",
        emit_method_type_params(&function.type_params),
        emit_type(&function.return_type),
        to_camel_case(&function.name),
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
            to_camel_case(name),
            emit_typed_initializer(ty, value)
        ),
        hir::Stmt::Set { name, value, .. } => {
            format!("{indent}{} = {};\n", to_camel_case(name), emit_expr(value))
        }
        hir::Stmt::SetCollection {
            collection,
            access,
            index,
            value,
            ..
        } => match access {
            hir::CollectionAccessKind::AtIndex => format!(
                "{indent}{}.set({}, {});\n",
                emit_expr(collection),
                emit_expr(index),
                emit_expr(value)
            ),
            hir::CollectionAccessKind::ForKey => format!(
                "{indent}{}.put({}, {});\n",
                emit_expr(collection),
                emit_expr(index),
                emit_expr(value)
            ),
        },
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
                "{indent}for (var {} : {}) {{\n",
                to_camel_case(item_name),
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
        Type::List(_) => format!("new {}(List.of({}))", emit_type(ty), emit_list_items(expr)),
        Type::Map(_, _) => format!("new {}(Map.ofEntries({}))", emit_type(ty), emit_map_entries(expr)),
        _ => emit_expr(expr),
    }
}

fn emit_list_items(expr: &hir::Expr) -> String {
    match &expr.kind {
        hir::ExprKind::List(items) => items.iter().map(emit_expr).collect::<Vec<_>>().join(", "),
        _ => emit_expr(expr),
    }
}

fn emit_map_entries(expr: &hir::Expr) -> String {
    match &expr.kind {
        hir::ExprKind::Map(entries) => entries
            .iter()
            .map(|entry| format!("Map.entry({}, {})", emit_expr(&entry.key), emit_expr(&entry.value)))
            .collect::<Vec<_>>()
            .join(", "),
        _ => emit_expr(expr),
    }
}

fn emit_expr(expr: &hir::Expr) -> String {
    match &expr.kind {
        hir::ExprKind::Integer(value) => value.to_string(),
        hir::ExprKind::Decimal(value) => value.clone(),
        hir::ExprKind::Boolean(value) => value.to_string(),
        hir::ExprKind::Text(value) => format!("{value:?}"),
        hir::ExprKind::Name(name) => to_camel_case(name),
        hir::ExprKind::List(items) => format!(
            "new {}(List.of({}))",
            emit_type(&expr.ty),
            items.iter().map(emit_expr).collect::<Vec<_>>().join(", ")
        ),
        hir::ExprKind::Map(entries) => format!(
            "new {}(Map.ofEntries({}))",
            emit_type(&expr.ty),
            entries
                .iter()
                .map(|entry| format!("Map.entry({}, {})", emit_expr(&entry.key), emit_expr(&entry.value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        hir::ExprKind::Pair { first, second } => {
            format!("new CrustPair<>({}, {})", emit_expr(first), emit_expr(second))
        }
        hir::ExprKind::Lambda {
            parameters, body, ..
        } => format!(
            "(({}) -> {})",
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
                format!("{}.{}", to_pascal_case(enum_name), to_screaming_snake(variant_name))
            }
        }
        hir::ExprKind::BuiltinCall { kind, arguments } => emit_builtin_call(kind, arguments),
        hir::ExprKind::Call { callee, arguments, .. } => format!(
            "{}({})",
            emit_expr(callee),
            arguments.iter().map(emit_expr).collect::<Vec<_>>().join(", ")
        ),
        hir::ExprKind::Wait { expr } => emit_expr(expr),
        hir::ExprKind::Member { base, member } => match &base.ty {
            Type::Pair(_, _) if member == "first" => format!("{}.first()", emit_expr(base)),
            Type::Pair(_, _) if member == "second" => format!("{}.second()", emit_expr(base)),
            _ => format!("{}.{}", emit_expr(base), to_camel_case(member)),
        },
        hir::ExprKind::Index { base, index } => match &base.ty {
            Type::Map(_, _) => format!("CrustRuntime.crustGetMap({}, {})", emit_expr(base), emit_expr(index)),
            Type::List(_) => format!("CrustRuntime.crustGetList({}, {})", emit_expr(base), emit_expr(index)),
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
            "CrustOption.<{}>some({})",
            emit_inner_optional_type(&expr.ty),
            emit_expr(value)
        ),
        hir::ExprKind::None => format!(
            "CrustOption.<{}>none()",
            emit_inner_optional_type(&expr.ty)
        ),
        hir::ExprKind::Ok(value) => format!(
            "CrustResult.<{}, {}>okValue({})",
            emit_result_ok_type(&expr.ty),
            emit_result_error_type(&expr.ty),
            emit_expr(value)
        ),
        hir::ExprKind::Error(value) => format!(
            "CrustResult.<{}, {}>errorValue({})",
            emit_result_ok_type(&expr.ty),
            emit_result_error_type(&expr.ty),
            emit_expr(value)
        ),
    }
}

fn emit_builtin_call(kind: &hir::BuiltinCallKind, arguments: &[hir::Expr]) -> String {
    match kind {
        hir::BuiltinCallKind::Length => match arguments[0].ty {
            Type::Text => format!("{}.length()", emit_expr(&arguments[0])),
            _ => format!("{}.size()", emit_expr(&arguments[0])),
        },
        hir::BuiltinCallKind::Contains => match arguments[0].ty {
            Type::Map(_, _) => format!("{}.containsKey({})", emit_expr(&arguments[0]), emit_expr(&arguments[1])),
            _ => format!(
                "{}.contains({})",
                emit_expr(&arguments[0]),
                emit_expr(&arguments[1])
            ),
        },
        hir::BuiltinCallKind::Append => format!(
            "crustAppend({}, {})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::ToText => format!("String.valueOf({})", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::ToJson => emit_json_expr(&arguments[0]),
        hir::BuiltinCallKind::SendHttp => format!(
            "crustSendHttp({}, {})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::ReadTextFile => format!(
            "crustReadTextFile({}, {})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::StartsWith => format!(
            "{}.startsWith({})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::EndsWith => format!(
            "{}.endsWith({})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::Trim => format!("{}.trim()", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Join => {
            format!("String.join({}, {})", emit_expr(&arguments[1]), emit_expr(&arguments[0]))
        }
        hir::BuiltinCallKind::Uppercase => format!("{}.toUpperCase()", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Lowercase => format!("{}.toLowerCase()", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Split => format!(
            "new ArrayList<>(Arrays.asList({}.split({})))",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::ReplaceAll => format!(
            "{}.replace({}, {})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1]),
            emit_expr(&arguments[2])
        ),
        hir::BuiltinCallKind::CurrentUnixSeconds => {
            String::from("java.time.Instant.now().getEpochSecond()")
        }
        hir::BuiltinCallKind::CurrentUnixMilliseconds => {
            String::from("java.time.Instant.now().toEpochMilli()")
        }
        hir::BuiltinCallKind::Absolute => format!("Math.abs({})", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Minimum => {
            format!("Math.min({}, {})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Maximum => {
            format!("Math.max({}, {})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Transform => {
            format!("crustTransform({}, {})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Filter => {
            format!("crustFilter({}, {})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Get => match arguments[0].ty {
            Type::Map(_, _) => format!(
                "CrustSafeRuntime.crustGetMapOptional({}, {})",
                emit_expr(&arguments[0]),
                emit_expr(&arguments[1])
            ),
            _ => format!(
                "CrustSafeRuntime.crustGetListOptional({}, {})",
                emit_expr(&arguments[0]),
                emit_expr(&arguments[1])
            ),
        },
        hir::BuiltinCallKind::IsSome => format!("{}.kind().equals(\"some\")", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::IsNone => format!("{}.kind().equals(\"none\")", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::ValueOr => format!(
            "({0}.kind().equals(\"some\") ? {0}.value() : {1})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::IsOk => format!("{}.kind().equals(\"ok\")", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::IsError => format!("{}.kind().equals(\"error\")", emit_expr(&arguments[0])),
    }
}

fn emit_json_expr(expr: &hir::Expr) -> String {
    let value = emit_expr(expr);
    emit_json_value(&value, &expr.ty)
}

fn emit_json_value(value: &str, ty: &Type) -> String {
    match ty {
        Type::Integer | Type::Decimal | Type::Boolean => format!("String.valueOf({value})"),
        Type::Text => format!("crustJsonText({value})"),
        Type::List(item) => {
            let item_json = emit_json_value("item", item);
            format!("crustJsonList({value}, item -> {item_json})")
        }
        Type::Map(key, item) if key.as_ref() == &Type::Text => {
            let item_json = emit_json_value("entryValue", item);
            format!("crustJsonMap({value}, entryValue -> {item_json})")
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
        Type::Integer => String::from("Integer"),
        Type::Decimal => String::from("Double"),
        Type::Boolean => String::from("Boolean"),
        Type::Text => String::from("String"),
        Type::Nothing => String::from("void"),
        Type::Function(_, _) => String::from("Object"),
        Type::Pair(first, second) => format!("CrustPair<{}, {}>", emit_type(first), emit_type(second)),
        Type::Named(name) => to_pascal_case(name),
        Type::Applied(name, arguments) => format!(
            "{}<{}>",
            to_pascal_case(name),
            arguments.iter().map(emit_type).collect::<Vec<_>>().join(", ")
        ),
        Type::TypeParam(name) => name.clone(),
        Type::Task(inner) => emit_type(inner),
        Type::List(item) => format!("ArrayList<{}>", emit_type(item)),
        Type::Map(key, value) => format!("HashMap<{}, {}>", emit_type(key), emit_type(value)),
        Type::Optional(inner) => format!("CrustOption<{}>", emit_type(inner)),
        Type::Result(ok, error) => format!("CrustResult<{}, {}>", emit_type(ok), emit_type(error)),
    }
}

fn emit_package_name(module_name: &str) -> String {
    module_name.to_string()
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

fn emit_method_type_params(type_params: &[String]) -> String {
    if type_params.is_empty() {
        String::new()
    } else {
        format!("<{}> ", type_params.join(", "))
    }
}

fn emit_tagged_variant_member_name(variant_name: &str) -> String {
    to_camel_case(variant_name)
}

fn emit_variant_factory_name(variant_name: &str) -> String {
    format!("from{}", to_pascal_case(variant_name))
}

fn emit_match_stmt(subject: &hir::Expr, arms: &[hir::MatchArm], depth: usize) -> String {
    let indent = "    ".repeat(depth);
    let subject_expr = emit_expr(subject);
    let mut out = String::new();
    for (index, arm) in arms.iter().enumerate() {
        let (condition, binding) = emit_match_condition(&subject_expr, &arm.pattern);
        out.push_str(&format!(
            "{indent}{} ({condition}) {{\n",
            if index == 0 { "if" } else { "else if" }
        ));
        if let Some((binding_name, binding_value)) = binding {
            out.push_str(&format!("{indent}    var {binding_name} = {binding_value};\n"));
        }
        out.push_str(&emit_block(&arm.body, depth + 1));
        out.push_str(&format!("{indent}}}"));
        if index + 1 == arms.len() {
            out.push_str(" else {\n");
            out.push_str(&format!(
                "{indent}    throw new IllegalStateException(\"unreachable match\");\n"
            ));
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
        hir::MatchPatternKind::Integer(value) => (format!("{subject_expr}.equals({value})"), None),
        hir::MatchPatternKind::Decimal(value) => (format!("{subject_expr}.equals({value})"), None),
        hir::MatchPatternKind::Boolean(value) => (format!("{subject_expr}.equals({value})"), None),
        hir::MatchPatternKind::Text(value) => (format!("{subject_expr}.equals({value:?})"), None),
        hir::MatchPatternKind::Some(binding) => (
            format!("{subject_expr}.kind().equals(\"some\")"),
            binding
                .as_ref()
                .map(|binding| (binding.clone(), format!("{subject_expr}.value()"))),
        ),
        hir::MatchPatternKind::None => (format!("{subject_expr}.kind().equals(\"none\")"), None),
        hir::MatchPatternKind::Ok(binding) => (
            format!("{subject_expr}.kind().equals(\"ok\")"),
            binding
                .as_ref()
                .map(|binding| (binding.clone(), format!("{subject_expr}.ok()"))),
        ),
        hir::MatchPatternKind::Error(binding) => (
            format!("{subject_expr}.kind().equals(\"error\")"),
            binding
                .as_ref()
                .map(|binding| (binding.clone(), format!("{subject_expr}.error()"))),
        ),
        hir::MatchPatternKind::Variant {
            variant_name,
            binding,
            payload_type,
            ..
        } => (
            format!("{subject_expr}.kind().equals({variant_name:?})"),
            if payload_type.is_some() {
                binding.as_ref().map(|binding| {
                    (
                        binding.clone(),
                        format!(
                            "{subject_expr}.{}()",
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
    module.functions.iter().any(|function| block_uses_safe_get(&function.body))
}

fn module_uses_append(module: &hir::Module) -> bool {
    module.functions.iter().any(|function| block_uses_append(&function.body))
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

fn block_uses_append(block: &hir::Block) -> bool {
    block.statements.iter().any(stmt_uses_append)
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

fn stmt_uses_append(statement: &hir::Stmt) -> bool {
    match statement {
        hir::Stmt::Let { value, .. } => expr_uses_append(value),
        hir::Stmt::Set { value, .. } => expr_uses_append(value),
        hir::Stmt::SetCollection {
            collection,
            index,
            value,
            ..
        } => expr_uses_append(collection) || expr_uses_append(index) || expr_uses_append(value),
        hir::Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expr_uses_append(condition)
                || block_uses_append(then_block)
                || else_block.as_ref().is_some_and(block_uses_append)
        }
        hir::Stmt::While { condition, body, .. } => {
            expr_uses_append(condition) || block_uses_append(body)
        }
        hir::Stmt::ForEach { iterable, body, .. } => {
            expr_uses_append(iterable) || block_uses_append(body)
        }
        hir::Stmt::Return { value, .. } => value.as_ref().is_some_and(expr_uses_append),
        hir::Stmt::Match { subject, arms, .. } => {
            expr_uses_append(subject) || arms.iter().any(|arm| block_uses_append(&arm.body))
        }
        hir::Stmt::Expr { expr, .. } => expr_uses_append(expr),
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

fn expr_uses_append(expr: &hir::Expr) -> bool {
    match &expr.kind {
        hir::ExprKind::BuiltinCall {
            kind: hir::BuiltinCallKind::Append,
            ..
        } => true,
        hir::ExprKind::BuiltinCall { arguments, .. } => arguments.iter().any(expr_uses_append),
        hir::ExprKind::List(items) => items.iter().any(expr_uses_append),
        hir::ExprKind::Map(entries) => entries
            .iter()
            .any(|entry| expr_uses_append(&entry.key) || expr_uses_append(&entry.value)),
        hir::ExprKind::Pair { first, second } => {
            expr_uses_append(first) || expr_uses_append(second)
        }
        hir::ExprKind::Lambda { body, .. } => expr_uses_append(body),
        hir::ExprKind::Call { callee, arguments, .. } => {
            expr_uses_append(callee) || arguments.iter().any(expr_uses_append)
        }
        hir::ExprKind::Wait { expr } => expr_uses_append(expr),
        hir::ExprKind::Member { base, .. } => expr_uses_append(base),
        hir::ExprKind::Index { base, index } => {
            expr_uses_append(base) || expr_uses_append(index)
        }
        hir::ExprKind::Unary { expr, .. } => expr_uses_append(expr),
        hir::ExprKind::Binary { left, right, .. } => {
            expr_uses_append(left) || expr_uses_append(right)
        }
        hir::ExprKind::RecordLiteral { fields, .. } => {
            fields.iter().any(|field| expr_uses_append(&field.value))
        }
        hir::ExprKind::Some(value)
        | hir::ExprKind::Ok(value)
        | hir::ExprKind::Error(value) => expr_uses_append(value),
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

fn indent_block(text: &str, depth: usize) -> String {
    let indent = "    ".repeat(depth);
    text.lines()
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("{indent}{line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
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

fn to_camel_case(input: &str) -> String {
    let pascal = to_pascal_case(input);
    let mut chars = pascal.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn to_screaming_snake(input: &str) -> String {
    let mut out = String::new();
    for (index, ch) in input.chars().enumerate() {
        if ch.is_ascii_uppercase() && index > 0 {
            out.push('_');
        }
        if ch == '-' || ch == '.' {
            out.push('_');
        } else {
            out.push(ch.to_ascii_uppercase());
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
    fn emits_java_enums_and_functions() {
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
        assert!(emitted.contains("package examples.status;"));
        assert!(emitted.contains("public enum OrderStatus { PENDING, PAID, CANCELLED }"));
        assert!(emitted.contains("public static OrderStatus normalizeStatus(Boolean wasPaid)"));
        assert!(emitted.contains("return OrderStatus.PENDING;"));
    }

    #[test]
    fn emits_java_checked_indexing_helpers() {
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
        assert!(emitted.contains("private static <T> T crustGetList(List<T> value, int index)"));
        assert!(emitted.contains("private static <K, V> V crustGetMap(Map<K, V> value, K key)"));
        assert!(emitted.contains("var numbers = new ArrayList<Integer>(List.of(1, 2, 3));"));
        assert!(emitted.contains("return CrustRuntime.crustGetMap(scores, name);"));
    }
}
