fn main() {
    println!("cargo:rerun-if-changed=../../assets/app.ico");
    println!("cargo:rerun-if-changed=fragmenta.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("../../assets/app.ico")
            .set_manifest_file("fragmenta.manifest")
            .compile()
            .expect("无法嵌入 Fragmenta 图标与应用清单");
    }
}
