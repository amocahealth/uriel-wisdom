use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn rust_string(value: &str) -> String {
    format!("{value:?}")
}

fn main() {
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is required"));
    let schema_dir = manifest_dir.join("../../schema");
    println!("cargo::rerun-if-changed={}", schema_dir.display());

    let mut migrations = Vec::new();
    let entries = fs::read_dir(&schema_dir)
        .unwrap_or_else(|error| panic!("failed reading {}: {error}", schema_dir.display()));

    for entry in entries {
        let entry = entry.unwrap_or_else(|error| panic!("failed reading schema entry: {error}"));
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("surql") {
            continue;
        }

        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_else(|| panic!("non-UTF-8 migration filename: {}", path.display()));
        let version_text = file_name
            .split_once('_')
            .map(|(version, _)| version)
            .unwrap_or_else(|| panic!("invalid migration filename: {file_name}"));
        let version = version_text
            .parse::<u32>()
            .unwrap_or_else(|error| panic!("invalid migration version in {file_name}: {error}"));

        migrations.push((version, file_name.to_owned(), path));
    }

    migrations.sort_by_key(|(version, file_name, _)| (*version, file_name.clone()));
    if migrations.is_empty() {
        panic!("no SurrealDB migrations found in {}", schema_dir.display());
    }
    if migrations[0].0 != 1 {
        panic!(
            "first SurrealDB migration must be version 1, found {}",
            migrations[0].0
        );
    }
    if migrations.windows(2).any(|pair| pair[1].0 != pair[0].0 + 1) {
        panic!(
            "SurrealDB migration versions must be unique and contiguous in {}",
            schema_dir.display()
        );
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR is required"));
    let mut generated = String::from(
        "pub(super) struct BundledMigration {\n\
         \tpub version: u32,\n\
         \tpub file_name: &'static str,\n\
         \tpub sql: &'static str,\n\
         }\n\n\
         pub(super) const MIGRATIONS: &[BundledMigration] = &[\n",
    );

    for (version, file_name, path) in &migrations {
        let path = absolute_path(path);
        generated.push_str(&format!(
            "\tBundledMigration {{ version: {version}, file_name: {}, sql: include_str!({}) }},\n",
            rust_string(file_name),
            rust_string(&path),
        ));
    }
    generated.push_str("];\n\n");

    let latest_version = migrations
        .last()
        .map(|(version, _, _)| *version)
        .expect("migration list is not empty");
    generated.push_str(&format!(
        "pub const SCHEMA_VERSION: u32 = {latest_version};\n"
    ));

    fs::write(out_dir.join("migrations.rs"), generated)
        .unwrap_or_else(|error| panic!("failed writing generated migrations: {error}"));
}

fn absolute_path(path: &Path) -> String {
    fs::canonicalize(path)
        .unwrap_or_else(|error| panic!("failed resolving {}: {error}", path.display()))
        .to_string_lossy()
        .into_owned()
}
