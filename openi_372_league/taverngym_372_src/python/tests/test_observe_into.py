"""fork (card BQ): BatchEnv.observe_into gives exactly what observe gives."""
import numpy as np

from taverngym import BatchEnv


def _play(controlled, steps, seed):
    env = BatchEnv(6, seed=seed, controlled=controlled, config={"turn_action_caps": [50]},
                   threads=3)
    rng = np.random.default_rng(seed)
    buf = None
    checked = 0
    for _ in range(steps):
        a = env.observe()
        buf = env.observe_into(buf)
        for k in ("features", "cards", "action_mask", "ready"):
            assert a[k].dtype == buf[k].dtype and a[k].shape == buf[k].shape, k
            assert np.array_equal(a[k], buf[k]), k
        checked += 1
        m = a["action_mask"]
        acts = (rng.random(m.shape) * m).argmax(axis=1)
        env.step(acts)
    return checked


def test_observe_into_equals_observe_one_seat():
    assert _play((0,), 300, 1) == 300


def test_observe_into_equals_observe_self_play():
    assert _play(tuple(range(8)), 300, 2) == 300


def test_observe_into_rejects_bad_buffers():
    env = BatchEnv(2, seed=0, controlled=(0,))
    out = env.observe_into()
    bad = dict(out)
    bad["features"] = np.zeros((2, 5), dtype=np.float32)
    try:
        env.observe_into(bad)
    except ValueError:
        pass
    else:
        raise AssertionError("bad shape accepted")
    ro = dict(out)
    ro["cards"] = out["cards"].copy()
    ro["cards"].setflags(write=False)
    try:
        env.observe_into(ro)
    except ValueError:
        pass
    else:
        raise AssertionError("read-only buffer accepted")


if __name__ == "__main__":
    for name, fn in sorted(globals().items()):
        if name.startswith("test_"):
            fn()
            print("ok", name)
