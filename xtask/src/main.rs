//! Builds the goose for the browser into `target/pages/wasm`, or with `scene` as its argument the picture
//! `test/browser/scene.mjs` looks at into `target/scene`.

use std::error::Error;
use std::path::Path;
use std::process::Command;
use std::{env, fs};

use wasm_bindgen_cli_support::Bindgen;

const TARGET: &str = "wasm32-unknown-unknown";

fn main() -> Result<(), Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().ok_or("no workspace")?;
    let scene = env::args().any(|a| a == "scene");
    let target = root.join("target");
    let out = target.join(if scene { "scene" } else { "pages/wasm" });

    let mut cargo = Command::new(env::var("CARGO")?);
    cargo.current_dir(root).args(["build", "--locked", "--package", "goose-web", "--profile", "wasm", "--target", TARGET]);
    cargo.arg("--target-dir").arg(&target);
    if scene {
        cargo.args(["--features", "scene"]);
    }
    if !cargo.status()?.success() {
        return Err("the goose does not compile".into());
    }

    if out.exists() {
        fs::remove_dir_all(&out)?;
    }
    let built = target.join(TARGET).join("wasm/goose_web.wasm");
    Bindgen::new()
        .input_path(built)
        .out_name("goose")
        .web(true)?
        .omit_default_module_path(false)
        .typescript(false)
        .remove_name_section(true)
        .generate(&out)?;
    println!("{} bytes in {}", fs::metadata(out.join("goose_bg.wasm"))?.len(), out.display());
    Ok(())
}
