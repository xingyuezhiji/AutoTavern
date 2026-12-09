//! Card BE: write the card attribute table for Python / external tools.
//!
//! usage: export_card_attrs <out_dir>
//! -> card_attrs.f32 (little-endian f32, rows x cols, row = observation card index, row 0 = empty)
//!    card_attrs.json (version, rows, cols, column names, card ids by row, card table fingerprint)

use std::fs;

use serde_json::json;
use taverngym::card_attrs::{ATTR_F, ATTR_VERSION, attr_names, table};
use taverngym::cards::db;

fn main() {
    let out = std::env::args()
        .nth(1)
        .expect("usage: export_card_attrs <out_dir>");
    fs::create_dir_all(&out).unwrap();
    let t = table();
    let bytes: Vec<u8> = t.iter().flat_map(|x| x.to_le_bytes()).collect();
    fs::write(format!("{out}/card_attrs.f32"), &bytes).unwrap();
    let mut ids = vec![String::new()];
    ids.extend(db().iter().map(|c| c.id.clone()));
    let meta = json!({
        "version": ATTR_VERSION,
        "rows": t.len() / ATTR_F,
        "cols": ATTR_F,
        "names": attr_names(),
        "ids": ids,
        "card_table_fingerprint": format!("{:016x}", db().fingerprint),
        "client_version": db().client_version,
    });
    fs::write(
        format!("{out}/card_attrs.json"),
        serde_json::to_string_pretty(&meta).unwrap(),
    )
    .unwrap();
    println!("rows {} cols {} -> {out}", t.len() / ATTR_F, ATTR_F);
}
