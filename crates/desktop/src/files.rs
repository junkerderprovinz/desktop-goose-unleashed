use std::sync::Arc;

/// Reads a file of `src/` by its path. All of them are part of the program.
pub type Files = Arc<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

/// The web windows bring all of `src/` along, and the goose takes hers from there.
pub fn embedded(context: tauri::Context) -> Files {
    Arc::new(move |path| Some(context.assets().get(&path.into())?.into_owned()))
}

#[cfg(test)]
pub fn on_disk() -> Files {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src");
    Arc::new(move |path| std::fs::read(root.join(path)).ok())
}
