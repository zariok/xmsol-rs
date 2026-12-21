//! Print what the legacy importer reads from a `.xol` file.
//! Usage: cargo run -p xmsol-store --example xol_dump -- <path>
fn main() {
    let path = std::env::args().nth(1).expect("usage: xol_dump <file.xol>");
    let bytes = std::fs::read(&path).expect("read file");
    match xmsol_store::import_xol_with_report(&bytes) {
        Ok((profile, report)) => {
            println!("{report:?}");
            println!(
                "{}",
                String::from_utf8_lossy(&profile.to_json().expect("json"))
            );
        }
        Err(e) => eprintln!("import failed: {e}"),
    }
}
