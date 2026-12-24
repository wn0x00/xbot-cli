#[path = "src/studio/guide/resources.rs"]
mod resources;

fn main() {
    println!("cargo:rerun-if-changed=skills");
    let bundles = resources::load(std::path::Path::new("skills")).expect("read standalone Skills");
    let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(
        output.join("skills.json"),
        serde_json::to_vec(&bundles).unwrap(),
    )
    .unwrap();
}
