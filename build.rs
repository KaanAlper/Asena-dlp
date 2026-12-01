use std::io::Write;

fn main() {
    // translations/<lang>/LC_MESSAGES/asena-dlp.po (tools/gen-translations.py); msgids are the plain English texts
    let cfg = slint_build::CompilerConfiguration::new()
        .with_style("fluent-dark".into())
        .with_bundled_translations("translations")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    println!("cargo:rerun-if-changed=translations");
    slint_build::compile_with_config("ui/app.slint", cfg).unwrap();
    println!("cargo:rerun-if-env-changed=ASENA_VERSION");

    // ui/icons/m/*.svg are Seal's own Material icons; a lookup table lets Rust hand them to rows by name.
    let dir = std::path::Path::new("ui/icons/m");
    println!("cargo:rerun-if-changed=ui/icons/m");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".svg").map(String::from)))
        .collect();
    names.sort();
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("icons.rs");
    let mut f = std::fs::File::create(out).unwrap();
    writeln!(f, "pub fn icon_bytes(name: &str) -> Option<&'static [u8]> {{\n    match name {{").unwrap();
    for n in &names {
        let abs = std::fs::canonicalize(dir.join(format!("{n}.svg"))).unwrap();
        writeln!(f, "        {n:?} => Some(include_bytes!({:?})),", abs.to_string_lossy()).unwrap();
    }
    writeln!(f, "        _ => None,\n    }}\n}}").unwrap();
}
