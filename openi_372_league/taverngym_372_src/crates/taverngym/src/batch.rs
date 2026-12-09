//! Batched environment for reinforcement-learning frameworks: many independent games
//! stepped together.
//!
//! Every game is a full eight-player lobby. The caller controls a fixed set of seats
//! (`controlled`: e.g. `[0]` for one learner against seven scripted bots, or all eight for
//! self-play); the other seats are played by [`crate::bot`]. A *slot* is one controlled
//! seat of one game: slot `i` is seat `controlled[i % k]` of game `i / k`, with
//! `k = controlled.len()`.
//!
//! One round of the protocol:
//! 1. [`BatchEnv::observe`] writes, for every slot, the player's observation
//!    ([`crate::obs::observe`]), its legal-action mask and whether it must act now
//!    (`ready`). Several seats of one game can be ready at once: the recruit phase is
//!    simultaneous.
//! 2. [`BatchEnv::step`] takes one action per slot (ignored for slots that are not ready),
//!    applies them seat by seat, lets the bots act, and runs every game on until one of its
//!    controlled seats must act again. Only the slots that were ready when the step began
//!    act; a seat that comes to need an action meanwhile acts after the next `observe`. It reports a [`SlotResult`] per slot: the reward
//!    (the placement reward when the seat's episode ends), whether it ended, the final
//!    placement, and whether the action was rejected.
//! 3. A game whose controlled seats have all finished starts again with a new seed (its
//!    episode index goes up). Seeds follow from the environment's seed, the game's index
//!    and the episode index, so a run is reproducible.
//!
//! Games run on `threads` worker threads; results do not depend on the number of threads.
//! [`BatchEnv::save`] and [`BatchEnv::load`] copy a game and its episode state exactly
//! (JSON, random generator included).
//!
//! fork: opponent-library seats ([`LibrarySpec`], card BW). Uncontrolled seats listed in the
//! library are not played by the bot: as soon as such a seat starts a recruit turn its board
//! is replaced by a library entry (fresh entity ids, hand and pending choices emptied, Tavern
//! Tier set), and at its next action point it ends the turn; outside the recruit phase it plays
//! the bot's choice computed on a copy. The order of operations is the one of the Python
//! prototype (`oplib_seat.py`: library seats as controlled seats, injection at `observe`
//! time, their actions applied in seat order with the caller's), so both give the same games.

use serde::{Deserialize, Serialize};

use crate::actions::{A_END, N_ACTIONS};
use crate::bot;
use crate::cards::{CardId, CardKind, db};
use crate::config::RulesConfig;
use crate::engine::{Game, Phase, StoppedReason};
use crate::env::placement_reward;
use crate::obs::{OBS_CARDS, OBS_FLOATS, observe};
use crate::state::{Minion, PlayerStats};
use crate::types::PlayerId;

/// One game of a [`BatchEnv`] and where its episode stands.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Episode {
    pub game: Game,
    /// The number of earlier episodes of this game index.
    pub index: u64,
    /// Per controlled seat: its episode has ended (eliminated, or the game is over).
    pub finished: Vec<bool>,
    /// fork (card BW): per seat, the turn its library entry was last written (library seats).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lib_turn: Vec<u32>,
    /// fork (card BW): library-seat actions the game refused (expected 0).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lib_errors: u32,
    /// fork (card BW 2): per seat, 1 + the index of its fixed library hero (0 = none yet).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lib_hero: Vec<u32>,
    /// fork (card BW 2): draws where the fixed hero had no entry for the round (the whole pool
    /// was used instead).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lib_fallbacks: u32,
}

fn is_zero(x: &u32) -> bool {
    *x == 0
}

/// fork (card BW): one library entry, a board as `put_entry` of tg-oplib writes it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LibEntry {
    /// Tavern Tier to set (none: keep the seat's tier).
    pub tier: Option<u8>,
    /// The minions (entity ids are replaced by fresh ones when written).
    pub board: Vec<Minion>,
    /// card BW 2, used when `LibrarySpec::extras`: Trinkets and Secrets (card ids; ids that are
    /// unknown, of another kind or not implemented, such as the log's empty-slot markers
    /// BG30_Trinket_1st / 2nd, are dropped when the library is set) and "this game" buffs `(kind, attack, health)`,
    /// kind = spell / gem / shop / undead / volumizer.
    #[serde(default)]
    pub trinkets: Vec<String>,
    #[serde(default)]
    pub secrets: Vec<String>,
    #[serde(default)]
    pub buffs: Vec<(String, i32, i32)>,
    #[serde(skip)]
    trinket_ids: Vec<CardId>,
    #[serde(skip)]
    secret_ids: Vec<CardId>,
}

/// fork (card BW 2): one hero of the fixed-hero mode and its own pools (same round keys and
/// weights as the level, restricted to this hero's entries).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LibHero {
    pub hero: String,
    pub pools: Vec<LibPool>,
}

/// fork (card BW 2): what `set_library` dropped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LibDropped {
    pub trinkets: u32,
    pub secrets: u32,
}

/// fork (card BW): the entries drawn for one round key.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LibPool {
    pub round: u32,
    /// Indices into `LibrarySpec::entries`.
    pub entries: Vec<u32>,
    /// Normalized cumulative weights as f64 bit patterns (exact transfer from Python).
    pub cum_bits: Vec<u64>,
}

/// fork (card BW): opponent-library seats of a [`BatchEnv`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LibrarySpec {
    /// Seats played from the library (never controlled ones).
    pub seats: Vec<PlayerId>,
    /// Seed of the entry draws (with the game index and episode index).
    pub run_seed: u64,
    /// Turns past this use the pool of round key `late`.
    pub late: u32,
    pub entries: Vec<LibEntry>,
    /// Sorted by `round`.
    pub pools: Vec<LibPool>,
    /// card BW 2: write the entry's Trinkets, Secrets and "this game" buffs too.
    #[serde(default)]
    pub extras: bool,
    /// card BW 2: non-empty = fixed-hero mode: each library seat gets one of these heroes at
    /// its first recruit turn (weights `hero_cum_bits`) and draws only that hero's entries
    /// (the whole pool for a round the hero has none).
    #[serde(default)]
    pub heroes: Vec<LibHero>,
    #[serde(default)]
    pub hero_cum_bits: Vec<u64>,
    #[serde(skip)]
    pub dropped: LibDropped,
}

/// The index drawn from normalized cumulative weights (f64 bit patterns) for `u` in [0, 1).
fn draw(cum_bits: &[u64], u: f64) -> usize {
    cum_bits
        .partition_point(|&c| f64::from_bits(c) <= u)
        .min(cum_bits.len() - 1)
}

/// card BW 2: the "this game" buffs of an entry into the player's stats (others zero).
fn set_buffs(st: &mut PlayerStats, buffs: &[(String, i32, i32)]) {
    (
        st.spell_atk,
        st.spell_hp,
        st.gem_atk,
        st.gem_hp,
        st.tavern_atk,
        st.tavern_hp,
    ) = (0, 0, 0, 0, 0, 0);
    (
        st.undead_atk,
        st.undead_hp,
        st.volumizer_atk,
        st.volumizer_hp,
    ) = (0, 0, 0, 0);
    for (k, a, h) in buffs {
        let slot = match k.as_str() {
            "spell" => (&mut st.spell_atk, &mut st.spell_hp),
            "gem" => (&mut st.gem_atk, &mut st.gem_hp),
            "shop" => (&mut st.tavern_atk, &mut st.tavern_hp),
            "undead" => (&mut st.undead_atk, &mut st.undead_hp),
            "volumizer" => (&mut st.volumizer_atk, &mut st.volumizer_hp),
            _ => continue,
        };
        (*slot.0, *slot.1) = (*a, *h);
    }
}

impl LibrarySpec {
    fn validate(&mut self, num_players: usize, controlled: &[PlayerId]) -> Result<(), String> {
        let d = db();
        let mut dropped = LibDropped::default();
        for e in self.entries.iter_mut() {
            e.trinket_ids = e
                .trinkets
                .iter()
                .filter_map(|t| {
                    d.find(t)
                        .filter(|&c| d.get(c).kind.is_trinket() && crate::script::implemented(c))
                })
                .collect();
            e.secret_ids = e
                .secrets
                .iter()
                .filter_map(|t| {
                    d.find(t).filter(|&c| {
                        d.get(c).id.starts_with("TB_Bacon_Secrets_")
                            && crate::script::implemented(c)
                    })
                })
                .collect();
            dropped.trinkets += (e.trinkets.len() - e.trinket_ids.len()) as u32;
            dropped.secrets += (e.secrets.len() - e.secret_ids.len()) as u32;
        }
        self.dropped = dropped;
        if self.heroes.len() != self.hero_cum_bits.len() {
            return Err("library heroes and hero_cum_bits differ in length".into());
        }
        for h in &self.heroes {
            if d.find(&h.hero)
                .is_none_or(|c| d.get(c).kind != CardKind::Hero)
            {
                return Err(format!("library hero {} is not a hero", h.hero));
            }
            for pl in &h.pools {
                if pl.entries.is_empty()
                    || pl.entries.len() != pl.cum_bits.len()
                    || pl.entries.iter().any(|&i| i as usize >= self.entries.len())
                {
                    return Err(format!(
                        "library pool of hero {} round {} is malformed",
                        h.hero, pl.round
                    ));
                }
            }
        }
        for &p in &self.seats {
            if p >= num_players || controlled.contains(&p) {
                return Err(format!("library seat {p}: out of range or controlled"));
            }
        }
        if self.pools.is_empty() || self.pools.windows(2).any(|w| w[0].round >= w[1].round) {
            return Err("library pools must be non-empty and sorted by round".into());
        }
        for pl in &self.pools {
            if pl.entries.is_empty()
                || pl.entries.len() != pl.cum_bits.len()
                || pl.entries.iter().any(|&i| i as usize >= self.entries.len())
            {
                return Err(format!("library pool of round {} is malformed", pl.round));
            }
        }
        Ok(())
    }

    /// Same as `oplib_seat.OpLibSeats.game_seed`.
    fn game_seed(&self, game: usize, index: u64) -> u64 {
        splitmix64(
            self.run_seed.wrapping_mul(0x9E37_79B1)
                ^ splitmix64((game as u64).wrapping_mul(1_000_003).wrapping_add(index)),
        )
    }

    /// Same draw as `oplib_seat.OpLib.pick`: the pool of the largest round key <=
    /// min(turn, late) (the first pool when none), weighted.
    fn pick(&self, seed: u64, turn: u32, seat: PlayerId) -> &LibEntry {
        let pool = self.pool_of(turn);
        let u = splitmix64(seed ^ (((turn as u64) << 8) | seat as u64)) as f64 / 2f64.powi(64);
        &self.entries[pool.entries[draw(&pool.cum_bits, u)] as usize]
    }

    fn pool_of(&self, turn: u32) -> &LibPool {
        let t = turn.min(self.late);
        self.pools
            .iter()
            .rev()
            .find(|pl| pl.round <= t)
            .unwrap_or(&self.pools[0])
    }

    /// card BW 2: the fixed hero of `seat` (an index into `heroes`).
    fn pick_hero(&self, seed: u64, seat: PlayerId) -> usize {
        let u = splitmix64(seed ^ 0x4845_524F_0000 ^ seat as u64) as f64 / 2f64.powi(64);
        draw(&self.hero_cum_bits, u)
    }

    /// card BW 2: an entry of hero `h` for the round key of `turn`, if the hero has one.
    fn pick_of_hero(&self, h: usize, seed: u64, turn: u32, seat: PlayerId) -> Option<&LibEntry> {
        let rk = self.pool_of(turn).round;
        let pool = self.heroes[h].pools.iter().find(|pl| pl.round == rk)?;
        let u = splitmix64(seed ^ (((turn as u64) << 8) | seat as u64)) as f64 / 2f64.powi(64);
        Some(&self.entries[pool.entries[draw(&pool.cum_bits, u)] as usize])
    }
}

/// What [`BatchEnv::step`] reports for one slot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlotResult {
    /// The placement reward when the seat's episode ends ([`placement_reward`]: 1st = 1,
    /// last = -1), plus [`BatchEnv::illegal_penalty`] when the action was rejected.
    pub reward: f32,
    /// The seat's episode ended in this step.
    pub done: bool,
    /// The final placement (1 = first) when `done`; 0 when a simulator guard stopped the
    /// game before it ended.
    pub placement: u8,
    /// The slot was ready and its action was illegal or out of range: it was ignored.
    pub rejected: bool,
}

/// Many games stepped together; see the module documentation.
pub struct BatchEnv {
    cfg: RulesConfig,
    seed: u64,
    controlled: Vec<PlayerId>,
    episodes: Vec<Episode>,
    threads: usize,
    /// Reward for a rejected action (the action is ignored).
    pub illegal_penalty: f32,
    /// fork (card BW): opponent-library seats.
    library: Option<LibrarySpec>,
}

/// One slot's observation outputs: features, card indices, legal mask, ready flag.
type ObsRow<'a> = (&'a mut [f32], &'a mut [i32], &'a mut [u8], &'a mut u8);

fn splitmix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn over(g: &Game) -> bool {
    g.is_over() || g.stopped_reason.is_some()
}

/// fork (card BW): the library seats that must act now.
fn lib_needing(g: &Game, lib: Option<&LibrarySpec>) -> Vec<PlayerId> {
    match lib {
        Some(l) if !over(g) => l
            .seats
            .iter()
            .copied()
            .filter(|&p| g.needs_action(p))
            .collect(),
        _ => Vec::new(),
    }
}

/// fork (card BW): write a library entry into every seat of `seats` that is in a recruit
/// turn without one yet (seat order; entity ids allocated as `inject` would).
fn lib_inject(lib: &LibrarySpec, gi: usize, e: &mut Episode, seats: &[PlayerId]) {
    if e.game.phase != Phase::Recruit {
        return;
    }
    let n = e.game.players.len();
    if e.lib_turn.len() < n {
        e.lib_turn.resize(n, u32::MAX);
    }
    let seed = lib.game_seed(gi, e.index);
    if !lib.heroes.is_empty() && e.lib_hero.len() < n {
        e.lib_hero.resize(n, 0);
    }
    for &p in seats {
        let turn = e.game.turn;
        if e.lib_turn[p] == turn {
            continue;
        }
        let entry = if lib.heroes.is_empty() {
            lib.pick(seed, turn, p)
        } else {
            if e.lib_hero[p] == 0 {
                let h = lib.pick_hero(seed, p);
                e.lib_hero[p] = h as u32 + 1;
                let cmd = crate::debug::DebugCmd::SetHero {
                    p,
                    hero: lib.heroes[h].hero.clone(),
                };
                if crate::debug::run_debug(&mut e.game, cmd).is_err() {
                    e.lib_errors += 1;
                }
            }
            let h = e.lib_hero[p] as usize - 1;
            match lib.pick_of_hero(h, seed, turn, p) {
                Some(x) => x,
                None => {
                    e.lib_fallbacks += 1;
                    lib.pick(seed, turn, p)
                }
            }
        };
        let mut board = entry.board.clone();
        for m in board.iter_mut() {
            m.eid = e.game.alloc_eid();
        }
        let pl = &mut e.game.players[p];
        pl.board = board;
        pl.hand.clear();
        pl.pending.clear();
        if let Some(t) = entry.tier {
            pl.tier = t;
        }
        if lib.extras {
            pl.trinkets = entry.trinket_ids.clone();
            pl.secrets = entry.secret_ids.clone();
            set_buffs(&mut pl.stats, &entry.buffs);
            // the logged stats already include the player-level bonuses
            e.game.adopt_bonuses(p);
        }
        e.lib_turn[p] = turn;
    }
}

/// fork (card BW): one round of library-seat actions, all chosen on the state before any of
/// them is applied (End Turn in the recruit phase, the bot's choice on a copy otherwise),
/// then applied in seat order by the caller.
fn lib_actions(e: &mut Episode, seats: &[PlayerId]) -> Vec<(PlayerId, usize)> {
    seats
        .iter()
        .map(|&p| {
            let a = if e.game.phase == Phase::Recruit {
                A_END
            } else {
                bot::choose_action(&mut e.game.clone(), p).encode()
            };
            (p, a)
        })
        .collect()
}

fn lib_apply(e: &mut Episode, p: PlayerId, a: usize) {
    if over(&e.game) || !e.game.needs_action(p) {
        return;
    }
    let legal = e.game.legal_mask(p);
    if !(a < legal.len() && legal[a] && e.game.apply_index(p, a).is_ok()) {
        e.lib_errors += 1;
    }
}

/// Let the bot seats act until a controlled seat must act, or the game is over.
/// fork (card BW): library seats are not played by the bot; when no controlled seat must act
/// but library seats must, they act (as the prototype's next step would).
fn advance_lib(e: &mut Episode, controlled: &[PlayerId], lib: Option<&LibrarySpec>, gi: usize) {
    let is_lib = |p: PlayerId| lib.is_some_and(|l| l.seats.contains(&p));
    for _ in 0..10_000 {
        let g = &mut e.game;
        if over(g) {
            return;
        }
        // Bots act whenever they need to, so that their turns end before combat.
        let mut progressed = false;
        for p in 0..g.players.len() {
            if !controlled.contains(&p) && !is_lib(p) && g.needs_action(p) {
                progressed |= bot::play_turn(g, p);
            }
        }
        if controlled.iter().any(|&p| g.needs_action(p)) {
            return;
        }
        let need = lib_needing(g, lib);
        if !need.is_empty() {
            let l = lib.unwrap();
            lib_inject(l, gi, e, &need);
            for (p, a) in lib_actions(e, &need) {
                lib_apply(e, p, a);
            }
            continue;
        }
        let g = &mut e.game;
        if !progressed {
            if !over(g) {
                g.stopped_reason = Some(StoppedReason::NoProgress);
            }
            return;
        }
    }
    let g = &mut e.game;
    if !over(g) && !controlled.iter().any(|&p| g.needs_action(p)) {
        g.stopped_reason = Some(StoppedReason::DriverGuard);
    }
}

/// Run `f` on consecutive chunks of `items` (and the matching chunks of `outs`, `per`
/// entries per item) on up to `threads` worker threads.
fn par_chunks<T: Send, O: Send>(
    threads: usize,
    items: &mut [T],
    outs: &mut [O],
    per: usize,
    f: impl Fn(usize, &mut [T], &mut [O]) + Sync,
) {
    let n = items.len();
    if n == 0 {
        return;
    }
    let chunk = n.div_ceil(threads.clamp(1, n));
    if chunk >= n {
        f(0, items, outs);
        return;
    }
    std::thread::scope(|s| {
        let jobs: Vec<_> = items
            .chunks_mut(chunk)
            .zip(outs.chunks_mut(chunk * per))
            .enumerate()
            .map(|(i, (it, out))| {
                let f = &f;
                crate::workers::spawn(s, move || f(i * chunk, it, out))
            })
            .collect();
        for j in jobs {
            j.join().expect("game worker panicked");
        }
    });
}

impl BatchEnv {
    /// `n_games` games of `cfg`, the seats in `controlled` played by the caller.
    pub fn new(
        n_games: usize,
        seed: u64,
        cfg: RulesConfig,
        controlled: Vec<PlayerId>,
        threads: usize,
    ) -> Result<BatchEnv, String> {
        cfg.validate()?;
        if n_games == 0 {
            return Err("n_games must be at least 1".into());
        }
        if controlled.is_empty() {
            return Err("at least one seat must be controlled".into());
        }
        let mut seen = vec![false; cfg.num_players];
        for &p in &controlled {
            if p >= cfg.num_players {
                return Err(format!("seat {p} out of range (0..{})", cfg.num_players));
            }
            if std::mem::replace(&mut seen[p], true) {
                return Err(format!("seat {p} is listed twice"));
            }
        }
        let mut env = BatchEnv {
            cfg,
            seed,
            controlled,
            episodes: Vec::new(),
            threads: threads.max(1),
            illegal_penalty: -0.01,
            library: None,
        };
        env.episodes = (0..n_games).map(|i| env.fresh(i, 0)).collect();
        Ok(env)
    }

    fn game_seed(&self, game: usize, index: u64) -> u64 {
        splitmix64(splitmix64(self.seed ^ splitmix64(game as u64)) ^ index)
    }

    fn fresh(&self, game: usize, index: u64) -> Episode {
        let g = Game::new(self.game_seed(game, index), self.cfg.clone());
        let mut e = Episode {
            game: g,
            index,
            finished: vec![false; self.controlled.len()],
            lib_turn: Vec::new(),
            lib_errors: 0,
            lib_hero: Vec::new(),
            lib_fallbacks: 0,
        };
        advance_lib(&mut e, &self.controlled, self.library.as_ref(), game);
        if let Some(l) = &self.library {
            let need = lib_needing(&e.game, Some(l));
            lib_inject(l, game, &mut e, &need);
        }
        e
    }

    /// fork (card BW): play `spec.seats` from the opponent library; every game restarts
    /// (episode index 0) so that no seat was played by the bot before.
    pub fn set_library(&mut self, mut spec: LibrarySpec) -> Result<(), String> {
        spec.validate(self.cfg.num_players, &self.controlled)?;
        self.library = Some(spec);
        self.episodes = (0..self.episodes.len()).map(|i| self.fresh(i, 0)).collect();
        Ok(())
    }

    /// fork (card BW): library-seat actions refused so far, summed over the current episodes.
    pub fn lib_errors(&self) -> u64 {
        self.episodes.iter().map(|e| e.lib_errors as u64).sum()
    }

    /// fork (card BW 2): fixed-hero draws that fell back to the whole pool (current episodes),
    /// and what `set_library` dropped (unknown Trinket / Secret ids).
    pub fn lib_info(&self) -> (u64, LibDropped) {
        let fb = self.episodes.iter().map(|e| e.lib_fallbacks as u64).sum();
        (
            fb,
            self.library.as_ref().map(|l| l.dropped).unwrap_or_default(),
        )
    }

    pub fn n_games(&self) -> usize {
        self.episodes.len()
    }

    /// The number of slots: games x controlled seats.
    pub fn n_slots(&self) -> usize {
        self.episodes.len() * self.controlled.len()
    }

    pub fn controlled(&self) -> &[PlayerId] {
        &self.controlled
    }

    pub fn config(&self) -> &RulesConfig {
        &self.cfg
    }

    /// Game `i` (for inspection: its state, `debug::view`, ...).
    pub fn game(&self, i: usize) -> &Game {
        &self.episodes[i].game
    }

    /// Episode `i`: the game and where its controlled seats stand.
    pub fn episode(&self, i: usize) -> &Episode {
        &self.episodes[i]
    }

    /// Write every slot's observation features (`n_slots x OBS_FLOATS`), card indices
    /// (`n_slots x OBS_CARDS`), legal mask (`n_slots x N_ACTIONS`, 1 = legal) and whether
    /// it must act now (`n_slots`, 1 = ready). A slot that is not ready has an all-zero
    /// mask; its observation is still that of its seat.
    pub fn observe(
        &self,
        floats: &mut [f32],
        cards: &mut [i32],
        masks: &mut [u8],
        ready: &mut [u8],
    ) -> Result<(), String> {
        let n = self.n_slots();
        for (name, len, want) in [
            ("floats", floats.len(), n * OBS_FLOATS),
            ("cards", cards.len(), n * OBS_CARDS),
            ("masks", masks.len(), n * N_ACTIONS),
            ("ready", ready.len(), n),
        ] {
            if len != want {
                return Err(format!("{name}: {len} entries, expected {want}"));
            }
        }
        let k = self.controlled.len();
        let controlled = &self.controlled;
        // One output row per slot, packed for the chunked workers.
        let mut rows: Vec<ObsRow> = floats
            .chunks_mut(OBS_FLOATS)
            .zip(cards.chunks_mut(OBS_CARDS))
            .zip(masks.chunks_mut(N_ACTIONS))
            .zip(ready.iter_mut())
            .map(|(((f, c), m), r)| (f, c, m, r))
            .collect();
        let mut eps: Vec<&Episode> = self.episodes.iter().collect();
        par_chunks(self.threads, &mut eps, &mut rows, k, |_, eps, rows| {
            for (e, rows) in eps.iter().zip(rows.chunks_mut(k)) {
                for (j, (f, c, m, r)) in rows.iter_mut().enumerate() {
                    let p = controlled[j];
                    let o = observe(&e.game, p);
                    f.copy_from_slice(&o.floats);
                    c.copy_from_slice(&o.cards);
                    let act = !e.finished[j] && !over(&e.game) && e.game.needs_action(p);
                    **r = act as u8;
                    if act {
                        for (dst, legal) in m.iter_mut().zip(e.game.legal_mask(p)) {
                            *dst = legal as u8;
                        }
                    } else {
                        m.fill(0);
                    }
                }
            }
        });
        Ok(())
    }

    /// Apply one action per slot (see the module documentation); `out` gets one result per
    /// slot.
    pub fn step(&mut self, actions: &[i64], out: &mut [SlotResult]) -> Result<(), String> {
        let n = self.n_slots();
        if actions.len() != n || out.len() != n {
            return Err(format!(
                "{} actions and {} results for {n} slots",
                actions.len(),
                out.len()
            ));
        }
        let k = self.controlled.len();
        let mut work: Vec<(&i64, &mut SlotResult)> = actions.iter().zip(out.iter_mut()).collect();
        let mut eps = std::mem::take(&mut self.episodes);
        {
            let this = &*self;
            par_chunks(self.threads, &mut eps, &mut work, k, |first, eps, work| {
                for (gi, (e, slots)) in eps.iter_mut().zip(work.chunks_mut(k)).enumerate() {
                    this.step_game(first + gi, e, slots);
                }
            });
        }
        self.episodes = eps;
        Ok(())
    }

    fn step_game(&self, gi: usize, e: &mut Episode, slots: &mut [(&i64, &mut SlotResult)]) {
        let n = e.game.players.len();
        // The seats that must act now, as the caller observed them. A seat that comes to
        // need an action while the others' actions are applied (a new turn's offer after
        // the last seat ended its turn) waits for the next `observe`.
        let ready: Vec<bool> = (0..self.controlled.len())
            .map(|j| !e.finished[j] && !over(&e.game) && e.game.needs_action(self.controlled[j]))
            .collect();
        // fork (card BW): library seats due now, their actions chosen before any is applied
        let lib = self.library.as_ref();
        let lib_need = lib_needing(&e.game, lib);
        if let Some(l) = lib {
            lib_inject(l, gi, e, &lib_need);
        }
        let mut lib_acts = lib_actions(e, &lib_need).into_iter().peekable();
        for (j, (a, r)) in slots.iter_mut().enumerate() {
            **r = SlotResult::default();
            let p = self.controlled[j];
            while let Some(&(q, la)) = lib_acts.peek() {
                if q > p {
                    break;
                }
                lib_apply(e, q, la);
                lib_acts.next();
            }
            if !ready[j] || over(&e.game) || !e.game.needs_action(p) {
                continue;
            }
            let legal = e.game.legal_mask(p);
            let ok = usize::try_from(**a)
                .ok()
                .filter(|&a| a < legal.len() && legal[a]);
            match ok.map(|a| e.game.apply_index(p, a)) {
                Some(Ok(())) => {}
                _ => {
                    r.rejected = true;
                    r.reward += self.illegal_penalty;
                }
            }
        }
        for (q, la) in lib_acts {
            lib_apply(e, q, la);
        }
        advance_lib(e, &self.controlled, lib, gi);
        for (j, (_, r)) in slots.iter_mut().enumerate() {
            let p = self.controlled[j];
            if !e.finished[j] && (over(&e.game) || !e.game.players[p].alive) {
                e.finished[j] = true;
                r.done = true;
                r.placement = e.game.players[p].placement;
                r.reward += placement_reward(r.placement, n);
            }
        }
        if e.finished.iter().all(|x| *x) {
            *e = self.fresh(gi, e.index + 1);
        } else if let Some(l) = lib {
            // the prototype writes the entries when it observes the new turn
            let need = lib_needing(&e.game, Some(l));
            lib_inject(l, gi, e, &need);
        }
    }

    /// Game `i` and its episode state as JSON.
    pub fn save(&self, i: usize) -> Result<String, String> {
        let e = self
            .episodes
            .get(i)
            .ok_or_else(|| format!("game {i} out of range"))?;
        serde_json::to_string(e).map_err(|e| e.to_string())
    }

    /// Replace game `i` by a saved one (`save`). The saved game must have this build's card
    /// table or a prefix of it (`compat::adopt_card_table`) and as many controlled seats as
    /// this environment.
    pub fn load(&mut self, i: usize, json: &str) -> Result<(), String> {
        if i >= self.episodes.len() {
            return Err(format!("game {i} out of range"));
        }
        let mut e: Episode = serde_json::from_str(json).map_err(|e| e.to_string())?;
        // fork: accept a state saved with an older prefix card table.
        crate::compat::adopt_card_table(&mut e.game)?;
        e.game.check_loaded()?;
        if e.finished.len() != self.controlled.len() {
            return Err(format!(
                "saved with {} controlled seats, this environment has {}",
                e.finished.len(),
                self.controlled.len()
            ));
        }
        self.episodes[i] = e;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn random_run(threads: usize, controlled: Vec<PlayerId>, steps: usize) -> Vec<SlotResult> {
        random_run_lib(threads, controlled, steps, None).0
    }

    fn random_run_lib(
        threads: usize,
        controlled: Vec<PlayerId>,
        steps: usize,
        lib: Option<LibrarySpec>,
    ) -> (Vec<SlotResult>, BatchEnv) {
        let mut env = BatchEnv::new(3, 11, RulesConfig::default(), controlled, threads).unwrap();
        if let Some(l) = lib {
            env.set_library(l).unwrap();
        }
        let n = env.n_slots();
        let (mut f, mut c) = (vec![0.0; n * OBS_FLOATS], vec![0; n * OBS_CARDS]);
        let (mut m, mut r) = (vec![0u8; n * N_ACTIONS], vec![0u8; n]);
        let mut out = vec![SlotResult::default(); n];
        let mut all = vec![];
        let mut rng = crate::rng::Rng::new(5);
        for _ in 0..steps {
            env.observe(&mut f, &mut c, &mut m, &mut r).unwrap();
            let actions: Vec<i64> = (0..n)
                .map(|s| {
                    let legal: Vec<usize> = (0..N_ACTIONS)
                        .filter(|&a| m[s * N_ACTIONS + a] == 1)
                        .collect();
                    // Random legal actions, ending the turn now and then so that games end.
                    if legal.is_empty() {
                        0
                    } else if legal.contains(&crate::actions::A_END) && rng.below(10) < 3 {
                        crate::actions::A_END as i64
                    } else {
                        legal[rng.below(legal.len())] as i64
                    }
                })
                .collect();
            env.step(&actions, &mut out).unwrap();
            all.extend_from_slice(&out);
        }
        (all, env)
    }

    // fork (card BW): two entries taken from bot boards of a game at turn 5.
    fn entry(tier: Option<u8>, board: Vec<Minion>) -> LibEntry {
        LibEntry {
            tier,
            board,
            trinkets: vec![],
            secrets: vec![],
            buffs: vec![],
            trinket_ids: vec![],
            secret_ids: vec![],
        }
    }

    fn lib_spec(seats: Vec<PlayerId>) -> LibrarySpec {
        // Bot boards of game 0 after a random run. After exactly 150 steps the game may have
        // just ended and started over (where that falls depends on the card data: hero armor,
        // pools...), with every board empty: take the first run length that leaves two boards.
        let boards = (0..40)
            .map(|k| {
                let (_, env) = random_run_lib(1, vec![0], 150 + 10 * k, None);
                let g = env.game(0);
                let mut boards: Vec<Vec<Minion>> =
                    (1..8).map(|p| g.players[p].board.clone()).collect();
                boards.retain(|b| !b.is_empty());
                boards
            })
            .find(|b| b.len() >= 2)
            .expect("need two non-empty bot boards");
        LibrarySpec {
            seats,
            run_seed: 7,
            late: 15,
            entries: vec![
                entry(Some(3), boards[0].clone()),
                entry(None, boards[1].clone()),
            ],
            pools: vec![LibPool {
                round: 1,
                entries: vec![0, 1],
                cum_bits: vec![0.5f64.to_bits(), 1.0f64.to_bits()],
            }],
            extras: false,
            heroes: vec![],
            hero_cum_bits: vec![],
            dropped: LibDropped::default(),
        }
    }

    // card BW 2: fixed hero + Trinkets / Secrets / buffs; a round the hero has no entry for
    // falls back to the whole pool.
    #[test]
    fn fixed_hero_and_extras_are_written() {
        let (_, env0) = random_run_lib(1, vec![0], 150, None);
        let hero_c = env0.game(0).players[1].hero.unwrap();
        let hero = db().get(hero_c).id.to_string();
        let mut spec = lib_spec((1..8).collect());
        spec.extras = true;
        spec.entries[0].trinkets = vec!["BG36_MagicItem_400".into(), "BG30_Trinket_1st".into()];
        spec.entries[0].secrets = vec!["TB_Bacon_Secrets_01".into()];
        spec.entries[0].buffs = vec![("undead".into(), 3, 1), ("spell".into(), 1, 0)];
        spec.pools.push(LibPool {
            round: 6,
            entries: vec![1],
            cum_bits: vec![1.0f64.to_bits()],
        });
        spec.heroes = vec![LibHero {
            hero: hero.clone(),
            pools: vec![LibPool {
                round: 1,
                entries: vec![0],
                cum_bits: vec![1.0f64.to_bits()],
            }],
        }];
        spec.hero_cum_bits = vec![1.0f64.to_bits()];
        let trinket = db().find("BG36_MagicItem_400").unwrap();
        let secret = db().find("TB_Bacon_Secrets_01").unwrap();
        let (_, env) = random_run_lib(2, vec![0], 2_000, Some(spec));
        let (fallbacks, dropped) = env.lib_info();
        assert_eq!(
            dropped,
            LibDropped {
                trinkets: 1,
                secrets: 0
            }
        );
        assert_eq!(env.lib_errors(), 0);
        let mut checked = 0;
        for e in &env.episodes {
            let g = &e.game;
            if g.phase != Phase::Recruit || g.turn >= 6 {
                continue;
            }
            for p in 1..8 {
                if g.players[p].alive && e.lib_turn.get(p) == Some(&g.turn) {
                    assert_eq!(g.players[p].hero, Some(hero_c));
                    assert_eq!(g.players[p].trinkets, vec![trinket]);
                    assert_eq!(g.players[p].secrets, vec![secret]);
                    let st = &g.players[p].stats;
                    assert_eq!(
                        (st.undead_atk, st.undead_hp, st.spell_atk, st.gem_atk),
                        (3, 1, 1, 0)
                    );
                    checked += 1;
                }
            }
        }
        // turns >= 6 use round key 6, which the hero has no entry for
        let late = env.episodes.iter().any(|e| e.game.turn >= 6);
        assert!(checked > 0 || late, "nothing to check");
        assert!(!late || fallbacks > 0 || env.episodes.iter().any(|e| e.index > 0));
    }

    #[test]
    fn library_seats_take_an_entry_each_recruit_turn() {
        let spec = lib_spec((1..8).collect());
        let cards = |b: &[Minion]| b.iter().map(|m| m.card).collect::<Vec<_>>();
        let want: Vec<_> = spec.entries.iter().map(|e| cards(&e.board)).collect();
        let mut env = BatchEnv::new(3, 11, RulesConfig::default(), vec![0], 2).unwrap();
        env.set_library(spec).unwrap();
        let n = env.n_slots();
        let (mut f, mut c) = (vec![0.0; n * OBS_FLOATS], vec![0; n * OBS_CARDS]);
        let (mut m, mut r) = (vec![0u8; n * N_ACTIONS], vec![0u8; n]);
        let mut out = vec![SlotResult::default(); n];
        let mut rng = crate::rng::Rng::new(5);
        let mut checked = 0;
        for _ in 0..3_000 {
            env.observe(&mut f, &mut c, &mut m, &mut r).unwrap();
            // one controlled seat: slot i = game i
            for (i, &ready) in r.iter().enumerate() {
                let g = env.game(i);
                if g.phase == Phase::Recruit && ready == 1 {
                    for p in 1..8 {
                        if g.players[p].alive {
                            assert!(want.contains(&cards(&g.players[p].board)), "seat {p}");
                            // A seat that has ended its turn may hold what its own end of turn
                            // effects gave it (Gem Rat's Gem Day); the next entry clears it.
                            assert!(
                                (g.players[p].hand.is_empty() || g.players[p].ended_turn)
                                    && g.players[p].pending.is_empty(),
                                "seat {p} turn {}: hand {:?}, pending {}",
                                g.turn,
                                g.players[p]
                                    .hand
                                    .iter()
                                    .map(|h| crate::cards::db().get(h.item.card()).id.as_str())
                                    .collect::<Vec<_>>(),
                                g.players[p].pending.len()
                            );
                            checked += 1;
                        }
                    }
                    let mut eids: Vec<_> = g
                        .players
                        .iter()
                        .flat_map(|q| q.board.iter().map(|m| m.eid))
                        .collect();
                    let k = eids.len();
                    eids.sort();
                    eids.dedup();
                    assert_eq!(eids.len(), k, "entity ids are unique");
                }
            }
            let actions: Vec<i64> = (0..n)
                .map(|s| {
                    let legal: Vec<usize> = (0..N_ACTIONS)
                        .filter(|&a| m[s * N_ACTIONS + a] == 1)
                        .collect();
                    if legal.is_empty() {
                        0
                    } else if legal.contains(&A_END) && rng.below(10) < 3 {
                        A_END as i64
                    } else {
                        legal[rng.below(legal.len())] as i64
                    }
                })
                .collect();
            env.step(&actions, &mut out).unwrap();
            assert!(out.iter().all(|x| !x.rejected));
        }
        assert!(checked > 100, "{checked}");
        assert_eq!(env.lib_errors(), 0);
        assert!(env.episodes.iter().any(|e| e.index > 0), "some games ended");
    }

    #[test]
    fn library_runs_do_not_depend_on_the_number_of_threads() {
        let a = random_run_lib(1, vec![0], 600, Some(lib_spec((1..8).collect())));
        let b = random_run_lib(3, vec![0], 600, Some(lib_spec((1..8).collect())));
        assert_eq!(a.0, b.0);
        for i in 0..3 {
            assert_eq!(a.1.save(i).unwrap(), b.1.save(i).unwrap());
        }
        // a mixed lobby (library seats 1..4, bots 5..7) and a saved game continues exactly
        let (_, mut c) = random_run_lib(2, vec![0], 300, Some(lib_spec(vec![1, 2, 3, 4])));
        let s = c.save(1).unwrap();
        c.load(2, &s).unwrap();
        assert_eq!(c.save(2).unwrap(), s);
    }

    #[test]
    fn a_library_seat_cannot_be_controlled() {
        let mut env = BatchEnv::new(1, 1, RulesConfig::default(), vec![0, 1], 1).unwrap();
        assert!(env.set_library(lib_spec(vec![1, 2])).is_err());
        assert!(env.set_library(lib_spec(vec![8])).is_err());
    }

    #[test]
    fn results_do_not_depend_on_the_number_of_threads() {
        assert_eq!(random_run(1, vec![0], 400), random_run(3, vec![0], 400));
    }

    #[test]
    fn episodes_end_with_a_placement_and_a_reward_in_range() {
        let all = random_run(2, vec![0, 3], 3_000);
        let done: Vec<&SlotResult> = all.iter().filter(|r| r.done).collect();
        assert!(!done.is_empty());
        for r in done {
            assert!((1..=8).contains(&r.placement), "{r:?}");
            assert!((-1.01..=1.0).contains(&r.reward), "{r:?}");
        }
        assert!(
            all.iter().all(|r| !r.rejected),
            "legal actions are never rejected"
        );
    }

    #[test]
    fn an_illegal_action_is_rejected_and_ignored() {
        let mut env = BatchEnv::new(1, 3, RulesConfig::default(), vec![0], 1).unwrap();
        let before = env.save(0).unwrap();
        let mut out = vec![SlotResult::default(); 1];
        env.step(&[N_ACTIONS as i64], &mut out).unwrap();
        assert!(out[0].rejected && out[0].reward < 0.0 && !out[0].done);
        assert_eq!(env.save(0).unwrap(), before);
    }

    #[test]
    fn a_saved_game_continues_exactly() {
        let mut a = BatchEnv::new(2, 9, RulesConfig::default(), vec![0], 1).unwrap();
        let mut out = vec![SlotResult::default(); 2];
        for _ in 0..30 {
            a.step(&[0, 0], &mut out).unwrap();
        }
        let mut b = BatchEnv::new(2, 1, RulesConfig::default(), vec![0], 1).unwrap();
        for i in 0..2 {
            b.load(i, &a.save(i).unwrap()).unwrap();
        }
        for _ in 0..50 {
            let mut oa = vec![SlotResult::default(); 2];
            let mut ob = vec![SlotResult::default(); 2];
            a.step(&[0, 0], &mut oa).unwrap();
            b.step(&[0, 0], &mut ob).unwrap();
            assert_eq!(oa, ob);
        }
        assert_eq!(a.save(1).unwrap(), b.save(1).unwrap());
    }

    #[test]
    fn bad_arguments_are_errors() {
        let cfg = RulesConfig::default;
        assert!(BatchEnv::new(0, 1, cfg(), vec![0], 1).is_err());
        assert!(BatchEnv::new(1, 1, cfg(), vec![], 1).is_err());
        assert!(BatchEnv::new(1, 1, cfg(), vec![8], 1).is_err());
        assert!(BatchEnv::new(1, 1, cfg(), vec![2, 2], 1).is_err());
        let mut env = BatchEnv::new(1, 1, cfg(), vec![0], 1).unwrap();
        let mut out = vec![SlotResult::default(); 2];
        assert!(env.step(&[0, 0], &mut out).is_err());
        assert!(env.load(0, "{}").is_err());
    }
}
