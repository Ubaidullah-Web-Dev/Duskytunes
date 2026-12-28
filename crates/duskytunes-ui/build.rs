//! Embeds assets/icons/*.svg as a name -> bytes table (src/widgets/icon.rs).
use std::fmt::Write;

fn main() {
    // Asked for while running: a path baked in goes stale when another checkout shares the target folder.
    let dir =
        std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets/icons");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .expect("assets/icons")
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".svg").map(str::to_string))
        .collect();
    names.sort();
    let mut out = String::from("pub static ICONS: &[(&str, &[u8])] = &[\n");
    for n in names {
        let p = dir.join(format!("{n}.svg"));
        writeln!(out, "    ({n:?}, include_bytes!({:?})),", p.display().to_string()).unwrap();
    }
    out.push_str("];\n");
    let dest = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("icons.rs");
    std::fs::write(dest, out).unwrap();
}
