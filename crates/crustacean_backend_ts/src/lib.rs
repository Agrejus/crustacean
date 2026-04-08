use std::collections::BTreeMap;

use crustacean_hir as hir;
use crustacean_types::Type;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmitOptions {
    pub external_packages: BTreeMap<String, ExternalPackageInterop>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalPackageInterop {
    pub package: String,
    pub mode: ExternalImportMode,
    pub symbol: Option<String>,
    pub member: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalImportMode {
    Default,
    Module,
    Namespace,
}

pub fn emit_module(module: &hir::Module) -> String {
    emit_module_with_options(module, &EmitOptions::default())
}

pub fn emit_module_with_options(module: &hir::Module, options: &EmitOptions) -> String {
    let mut out = String::new();

    if let Some(name) = &module.name {
        out.push_str(&format!("// module {name}\n\n"));
    }

    let external_imports = emit_external_imports(module, options);
    for import_line in &external_imports {
        out.push_str(&import_line);
        out.push('\n');
    }
    if !external_imports.is_empty() {
        out.push('\n');
    }

    if module_uses_read_text_file(module) {
        out.push_str("import * as fs from \"node:fs\";\nimport * as path from \"node:path\";\n\n");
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

    if module_uses_read_text_file(module) {
        out.push_str(
            "function crustReadTextFile(fileSystem: fileSystem, filePath: string): CrustResult<string, string> {\n    try {\n        const fullPath = path.join(fileSystem.basePath, filePath);\n        return { kind: \"ok\", value: fs.readFileSync(fullPath, \"utf8\") };\n    } catch (error) {\n        return { kind: \"error\", value: String(error) };\n    }\n}\n\n",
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
        out.push_str(&emit_function(function, options));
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

fn emit_function(function: &hir::FunctionDecl, options: &EmitOptions) -> String {
    let export = if function.exported { "export " } else { "" };
    let async_prefix = if function.runs_asynchronously { "async " } else { "" };
    let parameters = function
        .parameters
        .iter()
        .map(|param| format!("{}: {}", param.name, emit_type(&param.ty)))
        .collect::<Vec<_>>()
        .join(", ");
    let return_type = if function.runs_asynchronously {
        format!("Promise<{}>", emit_type(&function.return_type))
    } else {
        emit_type(&function.return_type)
    };

    let mut out = format!(
        "{export}{async_prefix}function {}{}({parameters}): {} {{\n",
        function.name,
        emit_type_params(&function.type_params),
        return_type
    );
    if let Some(binding) = &function.external_binding {
        let call_target = emit_external_call_target(function, binding, options);
        let arguments = function
            .parameters
            .iter()
            .map(|param| param.name.clone())
            .collect::<Vec<_>>()
            .join(", ");
        if function.return_type == Type::Nothing {
            out.push_str(&format!("    {call_target}({arguments});\n"));
        } else {
            out.push_str(&format!("    return {call_target}({arguments});\n"));
        }
    } else {
        out.push_str(&emit_block(&function.body, 1));
    }
    out.push_str("}\n");
    out
}

fn emit_external_imports(module: &hir::Module, options: &EmitOptions) -> Vec<String> {
    let mut imports = Vec::new();
    for function in &module.functions {
        let Some(binding) = &function.external_binding else {
            continue;
        };
        let package = options
            .external_packages
            .get(&binding.package_alias)
            .unwrap_or_else(|| panic!("missing external package mapping for `{}`", binding.package_alias));
        match package.mode {
            ExternalImportMode::Default => {
                let symbol = package
                    .symbol
                    .clone()
                    .unwrap_or_else(|| binding.package_alias.clone());
                let line = format!("import {symbol} from {:?};", package.package);
                if !imports.contains(&line) {
                    imports.push(line);
                }
            }
            ExternalImportMode::Namespace => {
                let symbol = package
                    .symbol
                    .clone()
                    .unwrap_or_else(|| binding.package_alias.clone());
                let line = format!("import * as {symbol} from {:?};", package.package);
                if !imports.contains(&line) {
                    imports.push(line);
                }
            }
            ExternalImportMode::Module => {
                let root_member = binding.member_path[0].clone();
                let local_name = external_local_name(function);
                let line = format!(
                    "import {{ {root_member} as {local_name} }} from {:?};",
                    package.package
                );
                if !imports.contains(&line) {
                    imports.push(line);
                }
            }
        }
    }
    imports
}

fn emit_external_call_target(
    function: &hir::FunctionDecl,
    binding: &hir::ExternalBindingDecl,
    options: &EmitOptions,
) -> String {
    let package = options
        .external_packages
        .get(&binding.package_alias)
        .unwrap_or_else(|| panic!("missing external package mapping for `{}`", binding.package_alias));
    match package.mode {
        ExternalImportMode::Module => {
            let mut path = external_local_name(function);
            if binding.member_path.len() > 1 {
                path.push('.');
                path.push_str(&binding.member_path[1..].join("."));
            }
            path
        }
        ExternalImportMode::Default | ExternalImportMode::Namespace => {
            let mut segments = vec![
                package
                    .symbol
                    .clone()
                    .unwrap_or_else(|| binding.package_alias.clone()),
            ];
            if let Some(member) = &package.member {
                segments.push(member.clone());
            }
            segments.extend(binding.member_path.iter().cloned());
            segments.join(".")
        }
    }
}

fn external_local_name(function: &hir::FunctionDecl) -> String {
    format!("crustExt{}", to_pascal_case(&function.name))
}

fn to_pascal_case(name: &str) -> String {
    let mut out = String::new();
    let mut uppercase_next = true;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            if uppercase_next {
                out.push(ch.to_ascii_uppercase());
                uppercase_next = false;
            } else {
                out.push(ch);
            }
        } else {
            uppercase_next = true;
        }
    }
    if out.is_empty() {
        String::from("External")
    } else {
        out
    }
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
        hir::Stmt::SetCollection {
            collection,
            access,
            index,
            value,
            ..
        } => match access {
            hir::CollectionAccessKind::AtIndex => format!(
                "{indent}{}[{}] = {};\n",
                emit_expr(collection),
                emit_expr(index),
                emit_expr(value)
            ),
            hir::CollectionAccessKind::ForKey => format!(
                "{indent}{}.set({}, {});\n",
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
        hir::ExprKind::Pair { first, second } => {
            format!("[{}, {}]", emit_expr(first), emit_expr(second))
        }
        hir::ExprKind::Lambda {
            parameters,
            return_type,
            body,
        } => format!(
            "(({}) : {} => {})",
            parameters
                .iter()
                .map(|param| format!("{}: {}", param.name, emit_type(&param.ty)))
                .collect::<Vec<_>>()
                .join(", "),
            emit_type(return_type),
            emit_expr(body)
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
        hir::ExprKind::Call { callee, arguments, .. } => format!(
            "{}({})",
            emit_expr(callee),
            arguments
                .iter()
                .map(emit_expr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        hir::ExprKind::Wait { expr } => format!("await {}", emit_expr(expr)),
        hir::ExprKind::Member { base, member } => match &base.ty {
            Type::Pair(_, _) if member == "first" => format!("{}[0]", emit_expr(base)),
            Type::Pair(_, _) if member == "second" => format!("{}[1]", emit_expr(base)),
            _ => format!("{}.{}", emit_expr(base), member),
        },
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
        hir::BuiltinCallKind::ToJson => emit_json_expr(&arguments[0]),
        hir::BuiltinCallKind::SendHttp => {
            unreachable!("HTTP capability emission should be rejected before TypeScript codegen")
        }
        hir::BuiltinCallKind::ReadTextFile => format!(
            "crustReadTextFile({}, {})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1])
        ),
        hir::BuiltinCallKind::StartsWith => {
            format!("{}.startsWith({})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::EndsWith => {
            format!("{}.endsWith({})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Trim => format!("{}.trim()", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Join => {
            format!("{}.join({})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Uppercase => format!("{}.toUpperCase()", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Lowercase => format!("{}.toLowerCase()", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Split => {
            format!("{}.split({})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::ReplaceAll => format!(
            "{}.split({}).join({})",
            emit_expr(&arguments[0]),
            emit_expr(&arguments[1]),
            emit_expr(&arguments[2])
        ),
        hir::BuiltinCallKind::CurrentUnixSeconds => String::from("Math.floor(Date.now() / 1000)"),
        hir::BuiltinCallKind::CurrentUnixMilliseconds => String::from("Date.now()"),
        hir::BuiltinCallKind::Absolute => format!("Math.abs({})", emit_expr(&arguments[0])),
        hir::BuiltinCallKind::Minimum => {
            format!("Math.min({}, {})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Maximum => {
            format!("Math.max({}, {})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Transform => {
            format!("{}.map({})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
        hir::BuiltinCallKind::Filter => {
            format!("{}.filter({})", emit_expr(&arguments[0]), emit_expr(&arguments[1]))
        }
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

fn emit_json_expr(expr: &hir::Expr) -> String {
    let value = emit_expr(expr);
    emit_json_value(&value, &expr.ty)
}

fn emit_json_value(value: &str, ty: &Type) -> String {
    match ty {
        Type::Integer | Type::Decimal | Type::Boolean | Type::Text => {
            format!("JSON.stringify({value})")
        }
        Type::List(item) => {
            let item_json = emit_json_value("item", item);
            format!("(\"[\" + {value}.map((item) => {item_json}).join(\",\") + \"]\")")
        }
        Type::Map(key, item) if key.as_ref() == &Type::Text => {
            let item_json = emit_json_value("entry[1]", item);
            format!(
                "(\"{{\" + Array.from({value}.entries()).sort((left, right) => left[0].localeCompare(right[0])).map((entry) => JSON.stringify(entry[0]) + \":\" + {item_json}).join(\",\") + \"}}\")"
            )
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
        Type::Function(parameters, return_type) => format!(
            "({}) => {}",
            parameters
                .iter()
                .enumerate()
                .map(|(index, parameter)| format!("arg{index}: {}", emit_type(parameter)))
                .collect::<Vec<_>>()
                .join(", "),
            emit_type(return_type)
        ),
        Type::Pair(first, second) => format!("[{}, {}]", emit_type(first), emit_type(second)),
        Type::Named(name) => name.clone(),
        Type::Applied(name, arguments) => format!(
            "{}<{}>",
            name,
            arguments.iter().map(emit_type).collect::<Vec<_>>().join(", ")
        ),
        Type::TypeParam(name) => name.clone(),
        Type::Task(inner) => format!("Promise<{}>", emit_type(inner)),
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

fn module_uses_read_text_file(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_read_text_file(&function.body))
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
        Type::Task(inner) => type_uses_option(inner),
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
        Type::Task(inner) => type_uses_result(inner),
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

fn block_uses_indexing(block: &hir::Block) -> bool {
    block.statements.iter().any(stmt_uses_indexing)
}

fn block_uses_safe_get(block: &hir::Block) -> bool {
    block.statements.iter().any(stmt_uses_safe_get)
}

fn block_uses_read_text_file(block: &hir::Block) -> bool {
    block.statements.iter().any(stmt_uses_read_text_file)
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

fn stmt_uses_read_text_file(statement: &hir::Stmt) -> bool {
    match statement {
        hir::Stmt::Let { value, .. } => expr_uses_read_text_file(value),
        hir::Stmt::Set { value, .. } => expr_uses_read_text_file(value),
        hir::Stmt::SetCollection {
            collection,
            index,
            value,
            ..
        } => {
            expr_uses_read_text_file(collection)
                || expr_uses_read_text_file(index)
                || expr_uses_read_text_file(value)
        }
        hir::Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expr_uses_read_text_file(condition)
                || block_uses_read_text_file(then_block)
                || else_block.as_ref().is_some_and(block_uses_read_text_file)
        }
        hir::Stmt::While { condition, body, .. } => {
            expr_uses_read_text_file(condition) || block_uses_read_text_file(body)
        }
        hir::Stmt::ForEach { iterable, body, .. } => {
            expr_uses_read_text_file(iterable) || block_uses_read_text_file(body)
        }
        hir::Stmt::Return { value, .. } => value.as_ref().is_some_and(expr_uses_read_text_file),
        hir::Stmt::Match { subject, arms, .. } => {
            expr_uses_read_text_file(subject)
                || arms.iter().any(|arm| block_uses_read_text_file(&arm.body))
        }
        hir::Stmt::Expr { expr, .. } => expr_uses_read_text_file(expr),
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
        hir::MatchPatternKind::Wildcard => (String::from("true"), None),
        hir::MatchPatternKind::Integer(value) => (format!("{subject_expr} === {value}"), None),
        hir::MatchPatternKind::Decimal(value) => (format!("{subject_expr} === {value}"), None),
        hir::MatchPatternKind::Boolean(value) => (format!("{subject_expr} === {value}"), None),
        hir::MatchPatternKind::Text(value) => (format!("{subject_expr} === {value:?}"), None),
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

fn expr_uses_read_text_file(expr: &hir::Expr) -> bool {
    match &expr.kind {
        hir::ExprKind::BuiltinCall {
            kind: hir::BuiltinCallKind::ReadTextFile,
            ..
        } => true,
        hir::ExprKind::BuiltinCall { arguments, .. } => arguments.iter().any(expr_uses_read_text_file),
        hir::ExprKind::List(items) => items.iter().any(expr_uses_read_text_file),
        hir::ExprKind::Map(entries) => entries
            .iter()
            .any(|entry| expr_uses_read_text_file(&entry.key) || expr_uses_read_text_file(&entry.value)),
        hir::ExprKind::Pair { first, second } => {
            expr_uses_read_text_file(first) || expr_uses_read_text_file(second)
        }
        hir::ExprKind::Lambda { body, .. } => expr_uses_read_text_file(body),
        hir::ExprKind::Call { callee, arguments, .. } => {
            expr_uses_read_text_file(callee) || arguments.iter().any(expr_uses_read_text_file)
        }
        hir::ExprKind::Wait { expr } => expr_uses_read_text_file(expr),
        hir::ExprKind::Member { base, .. } => expr_uses_read_text_file(base),
        hir::ExprKind::Index { base, index } => {
            expr_uses_read_text_file(base) || expr_uses_read_text_file(index)
        }
        hir::ExprKind::Unary { expr, .. } => expr_uses_read_text_file(expr),
        hir::ExprKind::Binary { left, right, .. } => {
            expr_uses_read_text_file(left) || expr_uses_read_text_file(right)
        }
        hir::ExprKind::RecordLiteral { fields, .. } => {
            fields.iter().any(|field| expr_uses_read_text_file(&field.value))
        }
        hir::ExprKind::Some(value)
        | hir::ExprKind::Ok(value)
        | hir::ExprKind::Error(value) => expr_uses_read_text_file(value),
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

function createUser
    visibility public
    parameter id as integer
    parameter name as text
    returns user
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
