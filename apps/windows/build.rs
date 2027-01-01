fn main() {
    slint_build::compile("ui/app.slint").expect("compile user interface");
    println!("cargo:rerun-if-changed=../../shared/branding/app.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let manifest = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
        let icon = manifest.join("../../shared/branding/app.ico");
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        let source = out.join("branding.rc");
        let resource = out.join("branding.res");
        std::fs::write(
            &source,
            format!("1 ICON \"{}\"\n", icon.to_string_lossy().replace('\\', "/")),
        )
        .expect("write Windows icon resource");
        let output = std::process::Command::new("rc.exe")
            .arg("/nologo")
            .arg("/fo")
            .arg(&resource)
            .arg(&source)
            .output()
            .expect("run Windows SDK resource compiler (use scripts/cargo-windows.ps1)");
        assert!(
            output.status.success(),
            "compile Windows icon: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        println!("cargo:rustc-link-arg={}", resource.display());
    }
}
