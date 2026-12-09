"""Batched environment: many eight-player games stepped together.

Each game is a full lobby. You control the seats in `controlled` (e.g. `(0,)` for one
learner against seven scripted bots, or `range(8)` for self-play); scripted bots play the
others. A *slot* is one controlled seat of one game: slot `i` is seat `controlled[i % k]` of
game `i // k`, with `k = len(controlled)`.

    env = BatchEnv(n_games=64, seed=0, controlled=(0,), threads=8)
    obs = env.observe()
    while training:
        actions = policy(obs["features"], obs["cards"], obs["action_mask"])  # int per slot
        rewards, dones, info = env.step(actions)
        obs = env.observe()

`observe()["ready"]` says which slots must act now; actions of the other slots are ignored.
Several seats of one game can be ready at once (the recruit phase is simultaneous). The
reward is the placement reward (1st = 1, last = -1) when a seat's episode ends, plus
`illegal_penalty` for a rejected action. A game whose controlled seats have all finished
starts again with a new seed. Results do not depend on `threads`.
"""

import json

import numpy as np

from taverngym._core import N_ACTIONS, OBS_CARDS, OBS_FLOATS
from taverngym._core import BatchEnv as _BatchEnv
from taverngym._core import Game


class BatchEnv:
    def __init__(self, n_games, seed=0, controlled=(0,), config=None, threads=1, library=None):
        """fork (card BW): `library` = opponent-library seats, a dict in the form of
        `taverngym::batch::LibrarySpec` (seats, run_seed, late, entries, pools); those seats
        are not played by the bot but take a library entry every recruit turn."""
        config_json = json.dumps(config) if config is not None else None
        library_json = json.dumps(library) if library is not None else None
        self._env = _BatchEnv(int(n_games), int(seed), [int(p) for p in controlled],
                              config_json, int(threads), library_json)

    def lib_errors(self):
        """fork (card BW): library-seat actions the games refused (expected 0)."""
        return self._env.lib_errors()

    def lib_info(self):
        """fork (card BW 2): {"fallbacks", "dropped_trinkets", "dropped_secrets"}."""
        fb, t, s = self._env.lib_info()
        return {"fallbacks": fb, "dropped_trinkets": t, "dropped_secrets": s}

    @property
    def n_games(self):
        return self._env.n_games

    @property
    def n_slots(self):
        return self._env.n_slots

    @property
    def controlled(self):
        return tuple(self._env.controlled)

    @property
    def illegal_penalty(self):
        return self._env.illegal_penalty

    @illegal_penalty.setter
    def illegal_penalty(self, value):
        self._env.illegal_penalty = float(value)

    def slot(self, i):
        """(game index, seat) of slot `i`."""
        k = len(self.controlled)
        return i // k, self.controlled[i % k]

    def observe(self):
        """Per slot: `features` float32 [n_slots, OBS_FLOATS], `cards` int32
        [n_slots, OBS_CARDS] (card embedding indices, 0 = empty), `action_mask` bool
        [n_slots, N_ACTIONS] and `ready` bool [n_slots]."""
        f, c, m, r = self._env.observe()
        n = self.n_slots
        return {
            "features": np.frombuffer(f, dtype="<f4").reshape(n, OBS_FLOATS).copy(),
            "cards": np.frombuffer(c, dtype="<i4").reshape(n, OBS_CARDS).copy(),
            "action_mask": np.frombuffer(m, dtype=np.uint8).reshape(n, N_ACTIONS).astype(bool),
            "ready": np.frombuffer(r, dtype=np.uint8).astype(bool),
        }

    def observe_into(self, out=None):
        """fork: the same as `observe`, written into reusable arrays (no byte objects, no
        copies). Pass the dict a previous call returned to reuse its memory; the arrays are
        overwritten by the next call, so copy what you keep. `action_mask` / `ready` are bool
        views of uint8 arrays."""
        n = self.n_slots
        if out is None:
            out = {"features": np.empty((n, OBS_FLOATS), dtype=np.float32),
                   "cards": np.empty((n, OBS_CARDS), dtype=np.int32),
                   "_mask_u8": np.empty((n, N_ACTIONS), dtype=np.uint8),
                   "_ready_u8": np.empty(n, dtype=np.uint8)}
            out["action_mask"] = out["_mask_u8"].view(bool)
            out["ready"] = out["_ready_u8"].view(bool)
        for key, dtype, shape in (("features", np.float32, (n, OBS_FLOATS)),
                                  ("cards", np.int32, (n, OBS_CARDS)),
                                  ("_mask_u8", np.uint8, (n, N_ACTIONS)),
                                  ("_ready_u8", np.uint8, (n,))):
            a = out[key]
            if (a.dtype != dtype or a.shape != shape or not a.flags.c_contiguous
                    or not a.flags.writeable):
                raise ValueError(f"{key}: need a writable C-contiguous {np.dtype(dtype)} {shape}")
        self._env.observe_into_ptr(out["features"].ctypes.data, out["cards"].ctypes.data,
                                   out["_mask_u8"].ctypes.data, out["_ready_u8"].ctypes.data)
        return out

    def step(self, actions):
        """Apply one action per slot. Returns (rewards float32 [n_slots], dones bool
        [n_slots], info) with `info["placement"]` (uint8, the final placement where done;
        0 if a simulator guard stopped the game) and `info["rejected"]` (bool)."""
        a = np.ascontiguousarray(np.asarray(actions).reshape(-1), dtype="<i8")
        if a.shape[0] != self.n_slots:
            raise ValueError(f"{a.shape[0]} actions for {self.n_slots} slots")
        rw, dn, pl, rj = self._env.step(a.tobytes())
        return (
            np.frombuffer(rw, dtype="<f4").copy(),
            np.frombuffer(dn, dtype=np.uint8).astype(bool),
            {
                "placement": np.frombuffer(pl, dtype=np.uint8).copy(),
                "rejected": np.frombuffer(rj, dtype=np.uint8).astype(bool),
            },
        )

    def save(self, i):
        """Game `i` and its episode state as JSON; `load(i, s)` restores it exactly."""
        return self._env.save(int(i))

    def load(self, i, state):
        self._env.load(int(i), state)

    def episode_index(self, i):
        return self._env.episode_index(int(i))

    def game(self, i) -> Game:
        """An independent copy of game `i` (inspect it with `view`, `state_json`...)."""
        return self._env.game(int(i))
