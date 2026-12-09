//! Loading states saved with an older card table.
//!
//! The card table only grows (`cards::FROZEN_LEN`): a newer build keeps every id where it was
//! and appends new cards. A state written with the older table is then a state of this one
//! whose pool table is shorter; `adopt_card_table` checks that the older table is a prefix of
//! this one and extends the pool with zero copies of the new cards (they were not in that
//! game's pool). Any other table is refused, as before.

use crate::cards::{CardDb, db};
use crate::engine::Game;

/// Make a loaded state usable with this build's card table (see the module doc), then
/// `Game::check_loaded` applies. A state from this table, or from before tables were recorded
/// (`card_table` 0), is left as it is.
pub fn adopt_card_table(g: &mut Game) -> Result<(), String> {
    adopt_card_table_with(g, db())
}

/// `adopt_card_table` against a given table (tests of table upgrades use a table built with
/// `CardDb::from_json`).
pub fn adopt_card_table_with(g: &mut Game, d: &CardDb) -> Result<(), String> {
    if g.card_table == 0 || g.card_table == d.fingerprint {
        return Ok(());
    }
    let n = d.prefix_len_of(g.card_table).ok_or_else(|| {
        format!(
            "the state was saved with another card table ({:016x}; this build has {:016x}, \
             and the saved one is not a prefix of it)",
            g.card_table, d.fingerprint
        )
    })?;
    if g.pool.counts.len() != n {
        return Err(format!(
            "the state's pool table has {} entries, its card table {n}",
            g.pool.counts.len()
        ));
    }
    g.pool.counts.resize(d.len(), 0);
    g.card_table = d.fingerprint;
    Ok(())
}
