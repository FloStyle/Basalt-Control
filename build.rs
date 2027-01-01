fn main() {
    println!("cargo:rerun-if-changed=app.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        tauri_winres::WindowsResource::new()
            .set_icon("app.ico")
            .set("FileDescription", "Basalt Control")
            .set("ProductName", "Basalt Control")
            .compile()
            .expect("Impossible d'intégrer les ressources Windows de Basalt Control");
    }
}
