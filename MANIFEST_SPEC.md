# Crustacean Manifest Spec

## Goal

The first Crustacean project manifest gives a project-level place to define:

- one selected compilation target at a time
- the project entry file and source roots
- portable package aliases
- backend-specific package coordinates for the selected target
- optional capability allow-lists for build-time validation
- manifest-backed source-level external function bindings on supported backends

The manifest is intentionally small. It is not a full host interop system, but the first slice now supports typed external function wrappers for selected backends.

## File Name

Use a repo-root TOML file named `crustacean.toml`.

The compiler command is:

```bash
crustc build [path-to-manifest]
```

If no path is given, `crustc build` looks for `crustacean.toml` in the current working directory.

## First-Version Shape

Supported top-level sections:

- `[project]`
- `[build]`
- `[capabilities]`
- `[packages.<alias>]`
- `[targets.<backend>]`
- `[targets.<backend>.packages.<alias>]`
- `[interop.<alias>]`

Example:

```toml
[project]
name = "my-app"
version = "0.1.0"
entry = "src/main.crs"
source_roots = ["src"]

[build]
target = "ts"
out_dir = "dist"

[capabilities]
allow = ["file", "time"]

[packages.lodash]
kind = "portable-alias"

[targets.ts]
out_file = "bundle.ts"

[targets.ts.packages.lodash]
package = "lodash"
version = "^4"

[interop.lodash]
mode = "namespace"
symbol = "_"
```

## Schema

### `[project]`

Required fields:

- `name`: human-facing project/package name
- `entry`: relative path to the Crustacean entry file

Optional fields:

- `version`: defaults to `"0.1.0"` if omitted
- `source_roots`: list of relative source directories; defaults to the directory that contains `entry`

### `[build]`

Required fields:

- `target`: one of `cs`, `go`, `java`, `js`, `py`, or `ts`
- `out_dir`: relative output directory for generated files

### `[capabilities]`

Optional fields:

- `allow`: list of explicitly allowed capabilities

Currently recognized capability names:

- `async`
- `file`
- `http`
- `time`

If `allow` is present, `crustc build` fails when the selected entry module requires a capability that is not listed.

### `[packages.<alias>]`

Portable package aliases are declared here.

Current fields:

- `kind`: currently only `portable-alias`

Example:

```toml
[packages.lodash]
kind = "portable-alias"
```

### `[targets.<backend>]`

Optional target-specific output metadata.

Current fields:

- `out_file`: override the generated output filename for that backend

### `[targets.<backend>.packages.<alias>]`

Backend-specific package coordinates for a portable alias.

Current fields:

- `package`: host package name
- `version`: optional host package version string

For the currently selected backend, every declared package alias must have a mapping in `targets.<selected-backend>.packages`.

### `[interop.<alias>]`

Manifest metadata for source-level external bindings.

Current fields:

- `mode`: one of `default`, `module`, or `namespace`
- `symbol`: optional host symbol hint
- `member`: optional host member hint

This metadata is now consumed by manifest-backed external function bindings on `ts` and `js`.

Current intent:

- `namespace`: import the package as a namespace/object and access bound members through that symbol
- `default`: import the package default value and access bound members through that symbol
- `module`: import the first bound member as a named export

## Validation Rules

The current compiler validates all of the following:

- `[project]` and `[build]` must exist
- `project.name`, `project.entry`, `build.target`, and `build.out_dir` must be non-empty
- `project.entry`, `project.source_roots`, and `build.out_dir` must be relative to the manifest directory
- `project.entry` must exist
- `project.entry` must live under one of the configured `project.source_roots`
- `build.target` must be a supported easy-tier backend
- `packages.<alias>.kind` must currently be `portable-alias`
- each `targets.<backend>.packages.<alias>` entry must refer to a declared alias
- each `interop.<alias>` entry must refer to a declared alias
- if packages are declared, the selected target must define a `[targets.<selected-backend>]` section
- if packages are declared, every alias must have a mapping for the selected target
- `capabilities.allow` entries must be recognized capability names
- external bindings on supported backends must reference declared manifest package aliases

## Build Behavior

`crustc build` performs this flow:

1. Load and validate `crustacean.toml`.
2. Load the configured `project.entry` source file.
3. Parse and lower the entry module.
4. Validate capability use against `[capabilities]` if present.
5. Validate backend support for the selected target.
6. Resolve any source-level `external binding <packageAlias.member>` declarations against manifest package metadata.
7. Emit one target-language source file into `build.out_dir`.
8. For `ts` and `js`, also generate `build.out_dir/package.json`.

Current default output filenames:

- `ts`: `<project.name>.ts`
- `js`: `<project.name>.js`
- `py`: `<project.name>.py`
- `go`: `<project.name>.go`
- `cs`: `<project.name>.cs`
- `java`: `CrustModule.java`

`targets.<backend>.out_file` can override the output filename for the selected backend.

## Generated Package Metadata

The first manifest slice only generates dependency metadata where it is already practical:

- `ts`: generates `package.json`
- `js`: generates `package.json`

The generated `package.json` currently includes:

- `name`
- `version`
- `private = true`
- `dependencies` collected from `targets.<selected-backend>.packages`

If multiple aliases map to the same host package with conflicting versions, the build fails.

## External Function Bindings

The first source-level external binding slice uses typed function declarations in Crustacean source:

```text
function chunkText
    visibility public
    external binding lodash.chunk
    parameter items as list of text
    parameter size as integer
    returns list of list of text
end
```

Rules for the first slice:

- the binding path must contain at least a package alias and one member
- the package alias must exist in `[packages]`
- the selected target must provide a matching package mapping
- `crustc build` is required so the compiler can read manifest metadata
- direct `emit-ts` and `emit-js` intentionally reject external bindings without a manifest
- `ts` and `js` currently support manifest-backed external bindings
- `py`, `go`, `cs`, and `java` currently reject them
- external functions may not declare `effects pure` or `runs asynchronously` in this first slice

## Current Non-Goals

The manifest does not yet implement:

- multi-file module resolution
- automatic dependency installation or lockfile generation
- backend publishing workflows
- cross-backend package abstraction beyond alias-to-coordinate metadata
- richer host value bindings beyond external function wrappers
- backend-independent interop semantics across all easy-tier targets

Those belong to the future interop/module layers, not this first manifest slice.
