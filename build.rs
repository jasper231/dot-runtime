use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=assets/v1.html");
    println!("cargo:rerun-if-changed=assets/connect-desktop.json");
    let source = fs::read_to_string("assets/v1.html").expect("read V1 HTML");
    let replacement =
        fs::read_to_string("assets/connect-desktop.json").expect("read desktop connection rules");
    let mut found = 0;
    let mut desktop = String::with_capacity(source.len() + replacement.len());
    for line in source.split_inclusive('\n') {
        if line.starts_with("const connectText=") {
            assert!(
                line.trim_end().ends_with(';'),
                "unexpected V1 connection declaration"
            );
            found += 1;
            desktop.push_str("const connectText=");
            desktop.push_str(replacement.trim());
            desktop.push(';');
            // Keep the replaced declaration's original line terminator too.
            // This also handles checked-out files edited with CRLF.
            desktop.push_str(if line.ends_with("\r\n") {
                "\r\n"
            } else if line.ends_with('\n') {
                "\n"
            } else {
                ""
            });
        } else {
            desktop.push_str(line);
        }
    }
    assert_eq!(found, 1, "expected precisely one V1 connection declaration");
    let root = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    fs::write(root.join("desktop.html"), desktop).expect("write native desktop HTML");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_icon(&root);
    }
}

// The public Windows recipe uses the MSVC Windows SDK Resource Compiler.
// Only the desktop executable gets the application icon; the CLI reporter
// and the macOS build remain unaffected.
fn embed_windows_icon(root: &std::path::Path) {
    println!("cargo:rerun-if-changed=packaging/DR.ico");
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("manifest directory"));
    let icon = manifest.join("packaging/DR.ico");
    assert!(icon.is_file(), "Missing packaging/DR.ico application icon");
    let rc = root.join("dot-runtime-icon.rc");
    // Windows filenames cannot contain double quotes. Forward slashes
    // avoid resource-script backslash escape ambiguities.
    let icon_literal = icon.to_string_lossy().replace('\\', "/");
    fs::write(&rc, format!(r#"1 ICON "{}""#, icon_literal) + "\n")
        .expect("write Windows icon resource");
    let resource = root.join("dot-runtime-icon.res");
    assert_eq!(
        env::var("CARGO_CFG_TARGET_ENV").as_deref(),
        Ok("msvc"),
        "Windows icon packaging requires the MSVC target/Windows SDK"
    );
    let status = std::process::Command::new("rc.exe")
        .arg("/nologo")
        .arg("/c65001")
        .arg("/fo")
        .arg(&resource)
        .arg(&rc)
        .status()
        .expect("rc.exe unavailable; initialize the Visual Studio Developer Command Prompt / Windows SDK");
    assert!(status.success(), "Windows resource compiler failed");
    println!(
        "cargo:rustc-link-arg-bin=dot-runtime={}",
        resource.display()
    );
}
