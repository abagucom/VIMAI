use std::{
    env, fs,
    path::{Path, PathBuf},
};

type ModuleEntry = (String, PathBuf);
const MOD_RS: &str = "mod.rs";

fn main() {
    let extensions_dir = extensions_dir();
    let generated_path = generated_path();

    println!("cargo:rerun-if-changed={}", extensions_dir.display());

    let modules = discover_modules(&extensions_dir);
    let generated = build_generated_extensions_source(&modules);

    fs::write(generated_path, generated).expect("generated extensions file should be written");
}

fn manifest_dir() -> PathBuf {
    PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("manifest dir should exist"))
}

fn extensions_dir() -> PathBuf {
    manifest_dir().join("extensions")
}

fn generated_path() -> PathBuf {
    PathBuf::from(env::var("OUT_DIR").expect("out dir should exist"))
        .join("generated_extensions.rs")
}

fn discover_modules(extensions_dir: &Path) -> Vec<ModuleEntry> {
    let mut entries = read_sorted_entries(extensions_dir);
    let mut modules = Vec::new();

    for path in entries.drain(..) {
        if let Some(module) = discover_module(&path) {
            modules.push(module);
        }
    }

    modules
}

fn read_sorted_entries(dir: &Path) -> Vec<PathBuf> {
    let mut entries = fs::read_dir(dir)
        .expect("extensions dir should be readable")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .collect::<Vec<PathBuf>>();
    entries.sort();
    entries
}

fn discover_module(path: &Path) -> Option<ModuleEntry> {
    if path.is_file() && is_rust_source(path) {
        return Some((module_name_from_file(path), path.to_path_buf()));
    }

    if path.is_dir() {
        let module_name = module_name_from_dir(path);
        let mod_rs = path.join(MOD_RS);
        if mod_rs.exists() {
            return Some((module_name, mod_rs));
        }
        let entry_rs = path.join(format!("{}.rs", module_name));
        if entry_rs.exists() {
            return Some((module_name, entry_rs));
        }
    }

    None
}

fn is_rust_source(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "rs")
}

fn module_name_from_file(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .expect("module name should be valid utf-8")
        .to_string()
}

fn module_name_from_dir(path: &Path) -> String {
    path.file_name()
        .and_then(|s| s.to_str())
        .expect("module name should be valid utf-8")
        .to_string()
}

fn build_generated_extensions_source(modules: &[ModuleEntry]) -> String {
    let mut generated = String::new();
    append_module_declarations(&mut generated, modules);
    append_registration_function(&mut generated, modules);
    generated
}

fn append_module_declarations(generated: &mut String, modules: &[ModuleEntry]) {
    for (module_name, module_path) in modules {
        println!("cargo:rerun-if-changed={}", module_path.display());
        let module_path_str = escaped_module_path(module_path);
        generated.push_str(&format!(
            "#[path = \"{module_path_str}\"]\npub mod {module_name};\n"
        ));
    }
}

fn escaped_module_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "\\\\")
}

fn append_registration_function(generated: &mut String, modules: &[ModuleEntry]) {
    generated.push_str(
        "\npub(crate) fn register_generated_extensions(\n    host: &mut SidebarHost,\n    cwd: &Path,\n    persisted: &crate::state::PersistedState,\n    config: &crate::config::Config,\n) {\n    let mut extensions = vec![\n",
    );

    for (module_name, _) in modules {
        generated.push_str(&format!(
            "        ({module_name}::SIDEBAR_NAV_ORDER, {module_name}::create_extension(cwd, persisted, config)),\n"
        ));
    }

    generated.push_str(
        "    ];\n    extensions.sort_by_key(|(order, _)| *order);\n    for (_, extension) in extensions {\n        host.register(extension);\n    }\n}\n",
    );
}

#[cfg(test)]
mod tests {
    #[test]
    fn compile_check() {
        assert!(true);
    }
}
