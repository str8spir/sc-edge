use std::fmt::Write;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tonic_prost_build::configure().compile_protos(&["proto/LiveMotion.proto"], &["proto"])?;
    // The settings window's files and SteamVR's library go into the program, so that it is one file.
    let root = std::env::var("CARGO_MANIFEST_DIR")?;
    let mut list = String::from("pub const INSIDE: &[(&str, &[u8])] = &[\n");
    for folder in ["pages", "ui"] {
        println!("cargo:rerun-if-changed={folder}");
        let mut names: Vec<_> = std::fs::read_dir(Path::new(&root).join(folder))?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        for name in names {
            writeln!(list, "    (\"{folder}/{name}\", include_bytes!({:?})),", format!("{root}/{folder}/{name}"))?;
        }
    }
    list += "];\n";
    let dll = Path::new(&root).join("package/openvr_api.dll");
    println!("cargo:rerun-if-changed=package/openvr_api.dll");
    if dll.is_file() {
        writeln!(list, "pub const OPENVR: &[u8] = include_bytes!({:?});", dll.display().to_string())?;
    } else {
        println!("cargo:warning=package/openvr_api.dll is not there: this build looks for it beside the program");
        list += "pub const OPENVR: &[u8] = &[];\n";
    }
    std::fs::write(Path::new(&std::env::var("OUT_DIR")?).join("inside.rs"), list)?;
    Ok(())
}
