fn main() {
    for file in ["app.rc", "../wintools/app.manifest", "../wintools/icons/player.ico"] {
        println!("cargo:rerun-if-changed={file}");
    }
    embed_resource::compile("app.rc", embed_resource::NONE).manifest_required().unwrap();
}
