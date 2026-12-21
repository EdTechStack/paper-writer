//! Writes `ui/src/ipc/bindings.ts`. CI runs this and fails if the file changed.
fn main() {
    app_lib::export_bindings().expect("export bindings");
    println!("wrote {}", app_lib::BINDINGS_PATH);
}
