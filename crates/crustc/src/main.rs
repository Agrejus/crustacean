use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use crustacean_backend_cs::emit_module as emit_cs_module;
use crustacean_backend_go::emit_module as emit_go_module;
use crustacean_backend_java::emit_module as emit_java_module;
use crustacean_backend_js::{
    emit_module as emit_js_module, emit_module_with_options as emit_js_module_with_options,
    EmitOptions as JsEmitOptions, ExternalImportMode as JsExternalImportMode,
    ExternalPackageInterop as JsExternalPackageInterop,
};
use crustacean_backend_py::emit_module as emit_py_module;
use crustacean_backend_ts::{
    emit_module as emit_ts_module, emit_module_with_options as emit_ts_module_with_options,
    EmitOptions as TsEmitOptions, ExternalImportMode as TsExternalImportMode,
    ExternalPackageInterop as TsExternalPackageInterop,
};
use crustacean_hir as hir;
use crustacean_formatter::format_program;
use crustacean_lexer::lex;
use crustacean_lowering::lower_program;
use crustacean_parser::parse_source;
use crustacean_source::SourceFile;
use crustacean_types::Type;

mod manifest;

#[derive(Debug, Parser)]
#[command(name = "crustc")]
#[command(about = "Early Crustacean reference compiler")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    Build {
        #[arg(default_value = manifest::DEFAULT_MANIFEST_FILE)]
        manifest: PathBuf,
    },
    Check { path: PathBuf },
    Lex { path: PathBuf },
    Parse { path: PathBuf },
    Fmt {
        path: PathBuf,
        #[arg(long)]
        write: bool,
        #[arg(long, conflicts_with = "write")]
        check: bool,
    },
    Lower { path: PathBuf },
    EmitCs { path: PathBuf },
    EmitJava { path: PathBuf },
    EmitJs { path: PathBuf },
    EmitPy { path: PathBuf },
    EmitTs { path: PathBuf },
    EmitGo { path: PathBuf },
}

fn main() {
    let cli = Cli::parse();

    if let Err(message) = run(cli.command) {
        eprintln!("{message}");
        std::process::exit(1);
    }
}

fn run(command: Command) -> Result<(), String> {
    match command {
        Command::Build { manifest } => build_project(&manifest),
        Command::Check { path } => {
            let source = load_source(&path)?;
            let parsed = parse_source(&source);

            for diagnostic in &parsed.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !parsed.diagnostics.is_empty() {
                return Err(format!(
                    "check failed for {} with {} diagnostic(s)",
                    path.display(),
                    parsed.diagnostics.len()
                ));
            }

            let lowered = lower_program(&parsed.program);
            for diagnostic in &lowered.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !lowered.diagnostics.is_empty() {
                return Err(format!(
                    "type check failed for {} with {} diagnostic(s)",
                    path.display(),
                    lowered.diagnostics.len()
                ));
            }

            println!(
                "ok: module={:?} declarations={} functions={} tokens={}",
                lowered.module.name,
                parsed.program.declarations.len(),
                lowered.module.functions.len(),
                parsed.token_count
            );
            Ok(())
        }
        Command::Lex { path } => {
            let source = load_source(&path)?;
            for token in lex(&source) {
                println!("{token:?}");
            }
            Ok(())
        }
        Command::Parse { path } => {
            let source = load_source(&path)?;
            let result = parse_source(&source);

            for diagnostic in &result.diagnostics {
                eprintln!("{diagnostic}");
            }

            println!("{:#?}", result.program);
            if result.diagnostics.is_empty() {
                Ok(())
            } else {
                Err(format!(
                    "parse completed with {} diagnostic(s)",
                    result.diagnostics.len()
                ))
            }
        }
        Command::Lower { path } => {
            let source = load_source(&path)?;
            let parsed = parse_source(&source);

            for diagnostic in &parsed.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !parsed.diagnostics.is_empty() {
                return Err(format!(
                    "cannot lower {} because parsing failed",
                    path.display()
                ));
            }

            let lowered = lower_program(&parsed.program);
            for diagnostic in &lowered.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !lowered.diagnostics.is_empty() {
                return Err(format!(
                    "lower completed with {} diagnostic(s)",
                    lowered.diagnostics.len()
                ));
            }

            println!("{:#?}", lowered.module);
            Ok(())
        }
        Command::Fmt { path, write, check } => {
            let source = load_source(&path)?;
            let result = parse_source(&source);

            for diagnostic in &result.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !result.diagnostics.is_empty() {
                return Err(String::from("cannot format source until parsing succeeds"));
            }

            let formatted = format_program(&result.program);
            if check {
                if source.text() == formatted {
                    println!("ok: {} is already formatted", path.display());
                    Ok(())
                } else {
                    Err(format!(
                        "format check failed for {}: source is not in canonical format",
                        path.display()
                    ))
                }
            } else if write {
                fs::write(&path, formatted)
                    .map_err(|error| format!("failed to write {}: {error}", path.display()))?;
                Ok(())
            } else {
                print!("{formatted}");
                Ok(())
            }
        }
        Command::EmitCs { path } => {
            let source = load_source(&path)?;
            let parsed = parse_source(&source);

            for diagnostic in &parsed.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !parsed.diagnostics.is_empty() {
                return Err(String::from("cannot emit C# until parsing succeeds"));
            }

            let lowered = lower_program(&parsed.program);
            for diagnostic in &lowered.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !lowered.diagnostics.is_empty() {
                return Err(String::from("cannot emit C# until lowering succeeds"));
            }
            ensure_backend_can_emit(&lowered.module, "cs")?;
            ensure_external_bindings_can_emit(&lowered.module, "cs", None)?;
            println!("{}", emit_cs_module(&lowered.module));
            Ok(())
        }
        Command::EmitJava { path } => {
            let source = load_source(&path)?;
            let parsed = parse_source(&source);

            for diagnostic in &parsed.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !parsed.diagnostics.is_empty() {
                return Err(String::from("cannot emit Java until parsing succeeds"));
            }

            let lowered = lower_program(&parsed.program);
            for diagnostic in &lowered.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !lowered.diagnostics.is_empty() {
                return Err(String::from("cannot emit Java until lowering succeeds"));
            }
            ensure_backend_can_emit(&lowered.module, "java")?;
            ensure_external_bindings_can_emit(&lowered.module, "java", None)?;

            println!("{}", emit_java_module(&lowered.module));
            Ok(())
        }
        Command::EmitTs { path } => {
            let source = load_source(&path)?;
            let parsed = parse_source(&source);

            for diagnostic in &parsed.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !parsed.diagnostics.is_empty() {
                return Err(String::from("cannot emit TypeScript until parsing succeeds"));
            }

            let lowered = lower_program(&parsed.program);
            for diagnostic in &lowered.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !lowered.diagnostics.is_empty() {
                return Err(String::from("cannot emit TypeScript until lowering succeeds"));
            }
            ensure_backend_can_emit(&lowered.module, "ts")?;
            ensure_external_bindings_can_emit(&lowered.module, "ts", None)?;
            println!("{}", emit_ts_module(&lowered.module));
            Ok(())
        }
        Command::EmitJs { path } => {
            let source = load_source(&path)?;
            let parsed = parse_source(&source);

            for diagnostic in &parsed.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !parsed.diagnostics.is_empty() {
                return Err(String::from("cannot emit JavaScript until parsing succeeds"));
            }

            let lowered = lower_program(&parsed.program);
            for diagnostic in &lowered.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !lowered.diagnostics.is_empty() {
                return Err(String::from("cannot emit JavaScript until lowering succeeds"));
            }
            ensure_backend_can_emit(&lowered.module, "js")?;
            ensure_external_bindings_can_emit(&lowered.module, "js", None)?;
            println!("{}", emit_js_module(&lowered.module));
            Ok(())
        }
        Command::EmitPy { path } => {
            let source = load_source(&path)?;
            let parsed = parse_source(&source);

            for diagnostic in &parsed.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !parsed.diagnostics.is_empty() {
                return Err(String::from("cannot emit Python until parsing succeeds"));
            }

            let lowered = lower_program(&parsed.program);
            for diagnostic in &lowered.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !lowered.diagnostics.is_empty() {
                return Err(String::from("cannot emit Python until lowering succeeds"));
            }
            ensure_backend_can_emit(&lowered.module, "py")?;
            ensure_external_bindings_can_emit(&lowered.module, "py", None)?;
            println!("{}", emit_py_module(&lowered.module));
            Ok(())
        }
        Command::EmitGo { path } => {
            let source = load_source(&path)?;
            let parsed = parse_source(&source);

            for diagnostic in &parsed.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !parsed.diagnostics.is_empty() {
                return Err(String::from("cannot emit Go until parsing succeeds"));
            }

            let lowered = lower_program(&parsed.program);
            for diagnostic in &lowered.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !lowered.diagnostics.is_empty() {
                return Err(String::from("cannot emit Go until lowering succeeds"));
            }
            ensure_backend_can_emit(&lowered.module, "go")?;
            ensure_external_bindings_can_emit(&lowered.module, "go", None)?;

            println!("{}", emit_go_module(&lowered.module));
            Ok(())
        }
    }
}

fn build_project(manifest_path: &PathBuf) -> Result<(), String> {
    let manifest = manifest::ProjectManifest::load(manifest_path)?;
    let source = load_source(manifest.entry_path())?;
    let parsed = parse_source(&source);

    for diagnostic in &parsed.diagnostics {
        eprintln!("{diagnostic}");
    }

    if !parsed.diagnostics.is_empty() {
        return Err(format!(
            "cannot build {} until parsing succeeds",
            manifest.entry_path().display()
        ));
    }

    let lowered = lower_program(&parsed.program);
    for diagnostic in &lowered.diagnostics {
        eprintln!("{diagnostic}");
    }

    if !lowered.diagnostics.is_empty() {
        return Err(format!(
            "cannot build {} until lowering succeeds",
            manifest.entry_path().display()
        ));
    }

    validate_manifest_capabilities(&manifest, &lowered.module)?;
    ensure_backend_can_emit(&lowered.module, manifest.selected_target().as_str())?;
    ensure_external_bindings_can_emit(
        &lowered.module,
        manifest.selected_target().as_str(),
        Some(&manifest),
    )?;

    let emitted = emit_module_for_target(&lowered.module, manifest.selected_target(), Some(&manifest))?;
    fs::create_dir_all(manifest.out_dir_path()).map_err(|error| {
        format!(
            "failed to create {}: {error}",
            manifest.out_dir_path().display()
        )
    })?;

    let output_path = manifest.out_dir_path().join(manifest.output_file_name());
    fs::write(&output_path, emitted)
        .map_err(|error| format!("failed to write {}: {error}", output_path.display()))?;

    let metadata_path = write_target_metadata(&manifest)?;
    println!(
        "built target={} project={} entry={} output={}",
        manifest.selected_target().as_str(),
        manifest.project.name,
        manifest.entry_path().display(),
        output_path.display()
    );
    if let Some(path) = metadata_path {
        println!("metadata={}", path.display());
    }

    Ok(())
}

fn ensure_backend_can_emit(module: &hir::Module, backend: &str) -> Result<(), String> {
    if matches!(backend, "go" | "java") && module_uses_async(module) {
        Err(format!(
            "backend `{backend}` does not yet support async functions or task-based execution"
        ))
    } else if matches!(backend, "ts" | "js") && module_uses_send_http(module) {
        Err(format!(
            "backend `{backend}` does not yet support HTTP capability calls"
        ))
    } else {
        Ok(())
    }
}

fn validate_manifest_capabilities(
    manifest: &manifest::ProjectManifest,
    module: &hir::Module,
) -> Result<(), String> {
    let Some(allowed) = manifest.capabilities.allow.as_ref() else {
        return Ok(());
    };

    let denied: Vec<_> = collect_required_capabilities(module)
        .into_iter()
        .filter(|capability| !allowed.contains(capability))
        .collect();
    if denied.is_empty() {
        return Ok(());
    }

    let capability_list = denied
        .into_iter()
        .map(|capability| capability.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    Err(format!(
        "{} does not allow required capabilities: {capability_list}",
        manifest.manifest_path.display()
    ))
}

fn collect_required_capabilities(module: &hir::Module) -> BTreeSet<manifest::Capability> {
    let mut capabilities = BTreeSet::new();

    if module_uses_async(module) {
        capabilities.insert(manifest::Capability::Async);
    }
    if module_uses_send_http(module) {
        capabilities.insert(manifest::Capability::Http);
    }
    if module_uses_read_text_file(module) {
        capabilities.insert(manifest::Capability::File);
    }
    if module_uses_time(module) {
        capabilities.insert(manifest::Capability::Time);
    }

    capabilities
}

fn emit_module_for_target(
    module: &hir::Module,
    target: manifest::BackendTarget,
    manifest: Option<&manifest::ProjectManifest>,
) -> Result<String, String> {
    Ok(match target {
        manifest::BackendTarget::Cs => emit_cs_module(module),
        manifest::BackendTarget::Go => emit_go_module(module),
        manifest::BackendTarget::Java => emit_java_module(module),
        manifest::BackendTarget::Js => {
            if module_uses_external_bindings(module) {
                let options = build_js_emit_options(module, manifest.expect("manifest required for JS external bindings"))?;
                emit_js_module_with_options(module, &options)
            } else {
                emit_js_module(module)
            }
        }
        manifest::BackendTarget::Py => emit_py_module(module),
        manifest::BackendTarget::Ts => {
            if module_uses_external_bindings(module) {
                let options = build_ts_emit_options(module, manifest.expect("manifest required for TS external bindings"))?;
                emit_ts_module_with_options(module, &options)
            } else {
                emit_ts_module(module)
            }
        }
    })
}

fn ensure_external_bindings_can_emit(
    module: &hir::Module,
    backend: &str,
    manifest: Option<&manifest::ProjectManifest>,
) -> Result<(), String> {
    if !module_uses_external_bindings(module) {
        return Ok(());
    }

    if !matches!(backend, "ts" | "js") {
        return Err(format!(
            "backend `{backend}` does not yet support manifest-backed external bindings"
        ));
    }

    let manifest = manifest.ok_or_else(|| {
        format!(
            "backend `{backend}` requires `crustc build` with a manifest to resolve external bindings"
        )
    })?;

    let target = manifest
        .selected_target_config()
        .ok_or_else(|| format!("build.target `{backend}` is missing target configuration"))?;
    for function in &module.functions {
        let Some(binding) = &function.external_binding else {
            continue;
        };
        if !manifest.packages.contains_key(&binding.package_alias) {
            return Err(format!(
                "external binding `{}` references unknown manifest package alias `{}`",
                function.name, binding.package_alias
            ));
        }
        if !target.packages.contains_key(&binding.package_alias) {
            return Err(format!(
                "external binding `{}` requires a selected-target package mapping for alias `{}`",
                function.name, binding.package_alias
            ));
        }
    }

    Ok(())
}

fn build_ts_emit_options(
    module: &hir::Module,
    manifest: &manifest::ProjectManifest,
) -> Result<TsEmitOptions, String> {
    let mut external_packages = std::collections::BTreeMap::new();
    let target = manifest
        .selected_target_config()
        .ok_or_else(|| format!("build.target `{}` is missing target configuration", manifest.selected_target().as_str()))?;
    for function in &module.functions {
        let Some(binding) = &function.external_binding else {
            continue;
        };
        if external_packages.contains_key(&binding.package_alias) {
            continue;
        }
        let package = target
            .packages
            .get(&binding.package_alias)
            .ok_or_else(|| format!("missing selected-target package mapping for alias `{}`", binding.package_alias))?;
        let interop = manifest.interop.get(&binding.package_alias);
        external_packages.insert(
            binding.package_alias.clone(),
            TsExternalPackageInterop {
                package: package.package.clone(),
                mode: map_ts_import_mode(interop.map(|item| item.mode)),
                symbol: interop.and_then(|item| item.symbol.clone()),
                member: interop.and_then(|item| item.member.clone()),
            },
        );
    }
    Ok(TsEmitOptions { external_packages })
}

fn build_js_emit_options(
    module: &hir::Module,
    manifest: &manifest::ProjectManifest,
) -> Result<JsEmitOptions, String> {
    let mut external_packages = std::collections::BTreeMap::new();
    let target = manifest
        .selected_target_config()
        .ok_or_else(|| format!("build.target `{}` is missing target configuration", manifest.selected_target().as_str()))?;
    for function in &module.functions {
        let Some(binding) = &function.external_binding else {
            continue;
        };
        if external_packages.contains_key(&binding.package_alias) {
            continue;
        }
        let package = target
            .packages
            .get(&binding.package_alias)
            .ok_or_else(|| format!("missing selected-target package mapping for alias `{}`", binding.package_alias))?;
        let interop = manifest.interop.get(&binding.package_alias);
        external_packages.insert(
            binding.package_alias.clone(),
            JsExternalPackageInterop {
                package: package.package.clone(),
                mode: map_js_import_mode(interop.map(|item| item.mode)),
                symbol: interop.and_then(|item| item.symbol.clone()),
                member: interop.and_then(|item| item.member.clone()),
            },
        );
    }
    Ok(JsEmitOptions { external_packages })
}

fn map_ts_import_mode(mode: Option<manifest::InteropMode>) -> TsExternalImportMode {
    match mode.unwrap_or(manifest::InteropMode::Namespace) {
        manifest::InteropMode::Default => TsExternalImportMode::Default,
        manifest::InteropMode::Module => TsExternalImportMode::Module,
        manifest::InteropMode::Namespace => TsExternalImportMode::Namespace,
    }
}

fn map_js_import_mode(mode: Option<manifest::InteropMode>) -> JsExternalImportMode {
    match mode.unwrap_or(manifest::InteropMode::Namespace) {
        manifest::InteropMode::Default => JsExternalImportMode::Default,
        manifest::InteropMode::Module => JsExternalImportMode::Module,
        manifest::InteropMode::Namespace => JsExternalImportMode::Namespace,
    }
}

fn write_target_metadata(manifest: &manifest::ProjectManifest) -> Result<Option<PathBuf>, String> {
    if !matches!(
        manifest.selected_target(),
        manifest::BackendTarget::Js | manifest::BackendTarget::Ts
    ) {
        return Ok(None);
    }

    let metadata_path = manifest.out_dir_path().join("package.json");
    let package_json = serde_json::json!({
        "name": manifest.project.name,
        "version": manifest.project.version,
        "private": true,
        "dependencies": manifest.package_dependencies()?,
    });
    let package_json_text = serde_json::to_string_pretty(&package_json)
        .map_err(|error| format!("failed to serialize package metadata: {error}"))?;
    fs::write(&metadata_path, format!("{package_json_text}\n"))
        .map_err(|error| format!("failed to write {}: {error}", metadata_path.display()))?;

    Ok(Some(metadata_path))
}

fn module_uses_async(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| {
            function.runs_asynchronously
                || type_uses_task(&function.return_type)
                || function.parameters.iter().any(|param| type_uses_task(&param.ty))
                || block_uses_async(&function.body)
        })
}

fn module_uses_send_http(module: &hir::Module) -> bool {
    module_uses_builtin_kind(module, &hir::BuiltinCallKind::SendHttp)
}

fn module_uses_read_text_file(module: &hir::Module) -> bool {
    module_uses_builtin_kind(module, &hir::BuiltinCallKind::ReadTextFile)
}

fn module_uses_time(module: &hir::Module) -> bool {
    module_uses_builtin_kind(module, &hir::BuiltinCallKind::CurrentUnixSeconds)
        || module_uses_builtin_kind(module, &hir::BuiltinCallKind::CurrentUnixMilliseconds)
}

fn module_uses_builtin_kind(module: &hir::Module, kind: &hir::BuiltinCallKind) -> bool {
    module
        .functions
        .iter()
        .any(|function| block_uses_builtin_kind(&function.body, kind))
}

fn module_uses_external_bindings(module: &hir::Module) -> bool {
    module
        .functions
        .iter()
        .any(|function| function.external_binding.is_some())
}

fn block_uses_builtin_kind(block: &hir::Block, kind: &hir::BuiltinCallKind) -> bool {
    block.statements.iter().any(|statement| stmt_uses_builtin_kind(statement, kind))
}

fn stmt_uses_builtin_kind(statement: &hir::Stmt, kind: &hir::BuiltinCallKind) -> bool {
    match statement {
        hir::Stmt::Let { value, .. } | hir::Stmt::Set { value, .. } => {
            expr_uses_builtin_kind(value, kind)
        }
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

fn block_uses_async(block: &hir::Block) -> bool {
    block.statements.iter().any(stmt_uses_async)
}

fn stmt_uses_async(statement: &hir::Stmt) -> bool {
    match statement {
        hir::Stmt::Let { value, .. } | hir::Stmt::Set { value, .. } => expr_uses_async(value),
        hir::Stmt::SetCollection {
            collection,
            index,
            value,
            ..
        } => expr_uses_async(collection) || expr_uses_async(index) || expr_uses_async(value),
        hir::Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            expr_uses_async(condition)
                || block_uses_async(then_block)
                || else_block.as_ref().is_some_and(block_uses_async)
        }
        hir::Stmt::While { condition, body, .. } => {
            expr_uses_async(condition) || block_uses_async(body)
        }
        hir::Stmt::ForEach { iterable, body, .. } => {
            expr_uses_async(iterable) || block_uses_async(body)
        }
        hir::Stmt::Return { value, .. } => value.as_ref().is_some_and(expr_uses_async),
        hir::Stmt::Match { subject, arms, .. } => {
            expr_uses_async(subject) || arms.iter().any(|arm| block_uses_async(&arm.body))
        }
        hir::Stmt::Expr { expr, .. } => expr_uses_async(expr),
    }
}

fn expr_uses_async(expr: &hir::Expr) -> bool {
    type_uses_task(&expr.ty)
        || match &expr.kind {
            hir::ExprKind::List(items) => items.iter().any(expr_uses_async),
            hir::ExprKind::Map(entries) => entries
                .iter()
                .any(|entry| expr_uses_async(&entry.key) || expr_uses_async(&entry.value)),
            hir::ExprKind::Pair { first, second } => {
                expr_uses_async(first) || expr_uses_async(second)
            }
            hir::ExprKind::Lambda { body, .. } => expr_uses_async(body),
            hir::ExprKind::Call { callee, arguments, .. } => {
                expr_uses_async(callee) || arguments.iter().any(expr_uses_async)
            }
            hir::ExprKind::Wait { expr } => expr_uses_async(expr) || true,
            hir::ExprKind::Member { base, .. } => expr_uses_async(base),
            hir::ExprKind::Index { base, index } => expr_uses_async(base) || expr_uses_async(index),
            hir::ExprKind::Unary { expr, .. } => expr_uses_async(expr),
            hir::ExprKind::Binary { left, right, .. } => expr_uses_async(left) || expr_uses_async(right),
            hir::ExprKind::RecordLiteral { fields, .. } => {
                fields.iter().any(|field| expr_uses_async(&field.value))
            }
            hir::ExprKind::EnumValue { payload, .. } => {
                payload.as_ref().is_some_and(|payload| expr_uses_async(payload))
            }
            hir::ExprKind::BuiltinCall { arguments, .. } => arguments.iter().any(expr_uses_async),
            hir::ExprKind::Some(value) | hir::ExprKind::Ok(value) | hir::ExprKind::Error(value) => {
                expr_uses_async(value)
            }
            hir::ExprKind::Integer(_)
            | hir::ExprKind::Decimal(_)
            | hir::ExprKind::Boolean(_)
            | hir::ExprKind::Text(_)
            | hir::ExprKind::Name(_)
            | hir::ExprKind::None => false,
        }
}

fn expr_uses_builtin_kind(expr: &hir::Expr, kind: &hir::BuiltinCallKind) -> bool {
    match &expr.kind {
        hir::ExprKind::BuiltinCall {
            kind: builtin_kind,
            ..
        } if builtin_kind == kind => true,
        hir::ExprKind::BuiltinCall { arguments, .. } => {
            arguments.iter().any(|argument| expr_uses_builtin_kind(argument, kind))
        }
        hir::ExprKind::List(items) => items.iter().any(|item| expr_uses_builtin_kind(item, kind)),
        hir::ExprKind::Map(entries) => entries
            .iter()
            .any(|entry| {
                expr_uses_builtin_kind(&entry.key, kind)
                    || expr_uses_builtin_kind(&entry.value, kind)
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
        hir::ExprKind::RecordLiteral { fields, .. } => {
            fields
                .iter()
                .any(|field| expr_uses_builtin_kind(&field.value, kind))
        }
        hir::ExprKind::EnumValue { payload, .. } => {
            payload
                .as_ref()
                .is_some_and(|payload| expr_uses_builtin_kind(payload, kind))
        }
        hir::ExprKind::Some(value) | hir::ExprKind::Ok(value) | hir::ExprKind::Error(value) => {
            expr_uses_builtin_kind(value, kind)
        }
        hir::ExprKind::Integer(_)
        | hir::ExprKind::Decimal(_)
        | hir::ExprKind::Boolean(_)
        | hir::ExprKind::Text(_)
        | hir::ExprKind::Name(_)
        | hir::ExprKind::None => false,
    }
}

fn load_source(path: &Path) -> Result<SourceFile, String> {
    SourceFile::load(path).map_err(|error| format!("failed to read {}: {error}", path.display()))
}
