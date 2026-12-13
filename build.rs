fn main() {
    println!("cargo:rerun-if-changed=icon/macaps.ico");
    println!("cargo:rerun-if-changed=macaps.manifest");

    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winresource::WindowsResource::new()
            .set_icon("icon/macaps.ico")
            .set_manifest_file("macaps.manifest")
            .compile()
            .expect("Failed to compile Windows resources");
    }
}
