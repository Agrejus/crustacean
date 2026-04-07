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
        hir::ExprKind::Call { callee, arguments } => format!(
            "{}({})",
            emit_expr(callee),
            arguments.iter().map(emit_expr).collect::<Vec<_>>().join(", ")
        ),
        hir::ExprKind::Member { base, member } => {
            format!("{}.{}", emit_expr(base), to_camel_case(member))
        }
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
        Type::Named(name) => to_pascal_case(name),
        Type::Applied(name, arguments) => format!(
            "{}<{}>",
            to_pascal_case(name),
            arguments.iter().map(emit_type).collect::<Vec<_>>().join(", ")
        ),
        Type::TypeParam(name) => name.clone(),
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

fn module_uses_append(module: &hir::Module) -> bool {
    module.functions.iter().any(|function| block_uses_append(&function.body))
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

fn stmt_uses_append(statement: &hir::Stmt) -> bool {
    match statement {
        hir::Stmt::Let { value, .. } => expr_uses_append(value),
        hir::Stmt::Set { value, .. } => expr_uses_append(value),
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
        hir::ExprKind::Call { callee, arguments } => {
            expr_uses_append(callee) || arguments.iter().any(expr_uses_append)
        }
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
        assert!(emitted.contains("private static <T> T crustGetList(List<T> value, int index)"));
        assert!(emitted.contains("private static <K, V> V crustGetMap(Map<K, V> value, K key)"));
        assert!(emitted.contains("var numbers = new ArrayList<Integer>(List.of(1, 2, 3));"));
        assert!(emitted.contains("return CrustRuntime.crustGetMap(scores, name);"));
    }
}
