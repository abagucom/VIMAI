use std::{env, fs, path::PathBuf};

fn main() {
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("manifest dir should exist"));
    let extensions_dir = manifest_dir.join("extensions");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("out dir should exist"));
    let generated_path = out_dir.join("generated_extensions.rs");

    println!("cargo:rerun-if-changed={}", extensions_dir.display());

    let mut entries = fs::read_dir(&extensions_dir)
        .expect("extensions dir should be readable")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .collect::<Vec<PathBuf>>();
    entries.sort();

    let mut modules = Vec::new();
    for path in entries {
        if path.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .expect("module name should be valid utf-8")
                .to_string();
            modules.push((name, path));
        } else if path.is_dir() {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .expect("module name should be valid utf-8")
                .to_string();
            let entry_rs = path.join(format!("{}.rs", name));
            if entry_rs.exists() {
                modules.push((name, entry_rs));
            }
        }
    }

    let mut generated = String::new();
    for (module_name, module_path) in &modules {
        println!("cargo:rerun-if-changed={}", module_path.display());
        let module_path_str = module_path.to_string_lossy().replace('\\', "\\\\");
        generated.push_str(&format!(
            "#[path = \"{module_path_str}\"]\npub mod {module_name};\n"
        ));
    }

    generated.push_str("\npub(crate) fn register_generated_extensions(\n    host: &mut SidebarHost,\n    cwd: &Path,\n    persisted: &crate::state::PersistedState,\n    config: &crate::config::Config,\n) {\n    let mut extensions = vec![\n");
    for (module_name, _) in &modules {
        generated.push_str(&format!(
            "        ({module_name}::SIDEBAR_NAV_ORDER, {module_name}::create_extension(cwd, persisted, config)),\n"
        ));
    }
    generated.push_str("    ];\n    extensions.sort_by_key(|(order, _)| *order);\n    for (_, extension) in extensions {\n        host.register(extension);\n    }\n}\n");

    fs::write(generated_path, generated).expect("generated extensions file should be written");
}

#[cfg(test)]
mod tests {
    #[test]
    fn compile_check() {
        assert!(true);
    }
}
