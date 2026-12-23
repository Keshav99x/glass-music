fn main() {
    println!("cargo:rerun-if-changed=res");
    let _ = embed_resource::compile("res/app.rc", embed_resource::NONE);
}
