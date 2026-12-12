fn main() {
    println!("cargo:rerun-if-changed=icon/macaps.ico");

    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winresource::WindowsResource::new()
            .set_icon("icon/macaps.ico")
            .compile()
            .expect("Failed to compile Windows resources");
    }
}