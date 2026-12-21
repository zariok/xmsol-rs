//! Converts the legacy XM Solitaire `.lng` files to Fluent `.ftl`.
//!
//! Usage: `lng2ftl [<original-source-root>] [<output-dir>]`
//! Defaults: `C:\Projects\xmsol-master` and `assets/i18n` of this workspace.

use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let src = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Projects\xmsol-master"));
    let out = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/i18n"));
    match xmsol_i18n::convert::run(&src, &out) {
        Ok(r) => {
            for (loc, n) in &r.counts {
                println!("{loc}: {n} keys");
            }
            for w in &r.warnings {
                eprintln!("warning: {w}");
            }
            println!("{} placeholder mismatches", r.placeholder_mismatches.len());
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
