fn main() {
    for file in ["app.rc", "../wintools/app.manifest", "../wintools/icons/player.ico"] {
        println!("cargo:rerun-if-changed={file}");
    }
    embed_resource::compile("app.rc", embed_resource::NONE).manifest_required().unwrap();
    // Only the release binary uses the native dialogs. Tests have no comdlg32 imports.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") && std::env::var("PROFILE").as_deref() == Ok("release") {
        println!("cargo:rustc-link-arg=/DELAYLOAD:comdlg32.dll");
        println!("cargo:rustc-link-arg=delayimp.lib");
    }
}
