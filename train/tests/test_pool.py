"""The engine's Python boundary (DESIGN §5): the pool's batches are well
formed, and a game played through it replays to the same result from its
seed, decks and decision log."""

import json

import numpy as np
import pytest
import zvtes_py


def random_actions(obs, rng):
    return [int(rng.integers(n)) for n in obs["opt_n"]]


def test_batches_are_well_formed():
    schema = json.loads(zvtes_py.schema())
    pool = zvtes_py.GamePool(8, ["policy", "random", "aggro", "wall"], seed=1, rotate=True)
    rng = np.random.default_rng(1)
    for _ in range(300):
        obs = pool.observe()
        b, t, _ = obs["tok_ids"].shape
        assert b == 8 and obs["tok_f"].shape == (b, t, schema["tok_f"])
        assert obs["opt_f"].shape[2] == schema["opt_f"]
        # Single-option windows are elided: a real decision has a choice.
        assert (obs["opt_n"] >= 2).all()
        for i in range(b):
            k = obs["tok_n"][i]
            ptr = obs["opt_ids"][i, : obs["opt_n"][i], 2:5]
            assert ((ptr >= 0) & (ptr <= k)).all()
            assert (obs["tok_ids"][i, k:] == 0).all()
            assert obs["opt_ids"][i, : obs["opt_n"][i], 1].max() < schema["vocab"]
        pool.act(random_actions(obs, rng))


def test_games_replay_from_their_log():
    pool = zvtes_py.GamePool(4, ["policy"] * 4, seed=7, keep_logs=True)
    rng = np.random.default_rng(7)
    done = []
    while len(done) < 4:
        done += pool.act(random_actions(pool.observe(), rng))
    for ep in done:
        assert not ep["truncated"]
        assert 60 <= ep["time_limit"] <= 90
        assert zvtes_py.replay(ep["seed"], ep["decks"], ep["log"], ep["time_limit"]) == ep["half_vps"]


def test_rollouts_never_attempt_a_futile_block():
    """Owner, 2026-10-15 ("mask in the bot layer, train and serve"): the
    engine offers futile block attempts (`Engine::block_can_reach`); a
    network seat is never offered one, and a window of futile attempts
    only is passed without asking it — the games replayed from their logs
    show none taken."""
    pool = zvtes_py.GamePool(4, ["policy"] * 4, seed=11, keep_logs=True)
    rng = np.random.default_rng(11)
    done = []
    while len(done) < 4:
        done += pool.act(random_actions(pool.observe(), rng))
    offered = only = 0
    for ep in done:
        f, taken, o, attempted = zvtes_py.futile_blocks(ep["seed"], ep["decks"], ep["log"], ep["time_limit"])
        assert taken == 0 and attempted == 0
        offered, only = offered + f, only + o
    assert offered > 0 and only > 0


def test_rollouts_never_withdraw():
    """A withdrawal (rulebook "Withdrawing from the Game") is masked as the
    server's bots mask it (`zvtes_policy::untrained`): offered once a
    library runs out (the New Blood minis' small libraries do), never
    announced by a network seat."""
    pool = zvtes_py.GamePool(4, ["policy"] * 4, seed=13, keep_logs=True)
    # 16 games: the first 8 to end can all end before a library runs out.
    pool.queue([{"seats": ["net:0"] * 4, "decks": [14, 15, 16, 17]}] * 16)
    rng = np.random.default_rng(13)
    done = []
    while len(done) < 16:
        done += pool.act(random_actions(pool.observe(), rng))
    offered = 0
    for ep in done:
        o, taken = zvtes_py.withdrawals(ep["seed"], ep["decks"], ep["log"], ep["time_limit"])
        assert taken == 0
        offered += o
    assert offered > 0


def test_queued_tables_route_rows_to_their_networks():
    pool = zvtes_py.GamePool(6, ["policy"] * 4, seed=3)
    specs = [
        {"seats": ["net:0", "net:1", "aggro", "net:1", "random"]},
        {"seats": ["net:2", "net:0", "wall", "random"], "decks": [14, 15, 16, 17]},
    ] * 20
    pool.queue(specs)
    rng = np.random.default_rng(3)
    done = []
    while len(done) < 12:
        obs = pool.observe()
        assert set(obs["agent"]) <= {0, 1, 2}
        done += pool.act(random_actions(obs, rng))
    queued = [ep for ep in done if ep["seats"] != ["net:0"] * 4]
    assert queued, "queued tables were played"
    for ep in queued:
        assert ep["seats"] in (specs[0]["seats"], specs[1]["seats"])
        assert len(ep["half_vps"]) == len(ep["seats"])
        if len(ep["seats"]) == 4:
            assert ep["decks"] == [14, 15, 16, 17]


def test_two_seat_games_play_the_variant():
    # Two seats: VEKN's two-player variant, played to the end and replayed.
    pool = zvtes_py.GamePool(2, ["policy"] * 2, seed=5, keep_logs=True)
    rng = np.random.default_rng(5)
    done = []
    while len(done) < 2:
        done += pool.act(random_actions(pool.observe(), rng))
    for ep in done:
        assert len(ep["decks"]) == 2
        assert zvtes_py.replay(ep["seed"], ep["decks"], ep["log"], ep["time_limit"]) == ep["half_vps"]


def test_only_tournament_and_two_player_tables():
    for n in (3, 6):
        with pytest.raises(ValueError):
            zvtes_py.GamePool(2, ["policy"] * n)
    pool = zvtes_py.GamePool(2, ["policy"] * 5)
    with pytest.raises(ValueError):
        pool.queue([{"seats": ["net:0", "aggro", "wall"]}])


def test_vocabulary_keys_and_deck_families():
    keys = zvtes_py.vocab_keys()
    assert len(keys) == json.loads(zvtes_py.schema())["vocab"]
    assert len(set(keys)) == len(keys) and keys[0] == "none"
    families = dict(zvtes_py.deck_families())
    assert len(families["precons"]) == 14 and len(families["minis"]) == 14
    assert len(families["anniversary"]) >= 1
    assert len(families["twda"]) >= 10
    names = zvtes_py.deck_names()
    assert sum(len(v) for v in families.values()) == len(names)
    pool = zvtes_py.GamePool(4, ["policy"] * 5, decks=families["twda"])
    assert pool.n_games == 4


def test_tables_deal_contested_crypts_as_they_come():
    """Owner, 2026-11-28 ("for training, let's allow for contest between
    crypts if that happens"): no redraw, a deck drawn twice at a table
    contests its whole crypt."""
    families = dict(zvtes_py.deck_families())
    pool = zvtes_py.GamePool(64, ["policy"] * 5, seed=2, decks=families["precons"])
    rng = np.random.default_rng(2)
    done = []
    while len(done) < 32:
        done += pool.act(random_actions(pool.observe(), rng))
    assert any(len(set(ep["decks"])) < len(ep["decks"]) for ep in done), "no precon twice in 32 tables: contests redrawn"


def test_each_network_reads_its_own_observation():
    """`obs=8` with `net_obs=[(1, 7)]`: learner reads `V8` (active polarity
    columns and `obs_mech[108..]`), frozen `net:1` reads `V7` (zeroed
    `V8`-only columns); unsupported obs versions raise `ValueError`."""
    pool = zvtes_py.GamePool(
        16, ["net:0", "net:1", "net:0", "net:1"], seed=4, rotate=True, obs=8, net_obs=[(1, 7)]
    )
    rng = np.random.default_rng(4)
    seen = {0: 0, 1: 0}
    v8_active = 0
    for _ in range(120):
        obs = pool.observe()
        for i, agent in enumerate(obs["agent"]):
            o = int(obs["opt_n"][i])
            if agent == 0:
                v8_active += int((obs["opt_f"][i, :o, 28:] != 0).any())
                v8_active += int((obs["obs_mech"][i, :, 108:] != 0).any())
            else:
                assert not (obs["opt_f"][i, :o, 28:] != 0).any()
                assert not (obs["seat_ctx"][i, :, 73:] != 0).any()
                assert not (obs["obs_mech"][i, :, 108:] != 0).any()
            seen[int(agent)] += 1
        pool.act(random_actions(obs, rng))
    assert all(seen.values()) and v8_active > 0
    for bad in (1, 5, 6, 9, 10):
        with pytest.raises(ValueError):
            zvtes_py.GamePool(1, ["net:0"] * 4, obs=bad)


def test_default_politics_answer_the_terms():
    """`politics=True`: referendum terms are answered by rule, never sent to
    Python, and games still replay from their log (the engine's indices)."""
    names = zvtes_py.deck_names()
    political = [i for i, n in enumerate(names) if n.split(" (")[0] in ("Ventrue", "Toreador", "Lasombra")]
    terms = 21  # WindowLabel::ReferendumTerms
    seen = {}
    for politics in (False, True):
        pool = zvtes_py.GamePool(
            8, ["net:0"] * 4, seed=3, decks=political, keep_logs=True, politics=politics
        )
        rng = np.random.default_rng(3)
        rows, done = 0, []
        while len(done) < 8:
            obs = pool.observe()
            rows += int((obs["window"] == terms).sum())
            done += pool.act(random_actions(obs, rng))
        seen[politics] = rows
        for ep in done:
            assert zvtes_py.replay(ep["seed"], ep["decks"], ep["log"], ep["time_limit"]) == ep["half_vps"]
    assert seen[False] > 0 and seen[True] == 0


OWNER_GAME = "data/records/zero-vtes-replay-2026-10-04T12-09-51-567Z.json"


def test_habit_seats_and_the_learners_habits():
    """`net:k+habits`: a network seat playing with the punishing habits
    (`zvtes_env::habits`), named apart in episodes; `habits()` counts the
    learner's offered and taken habits, then resets."""
    table = ["net:0", "net:1+habits", "net:1", "net:1+habits"]
    pool = zvtes_py.GamePool(8, table, seed=5)
    rng = np.random.default_rng(5)
    done = []
    while len(done) < 8:
        obs = pool.observe()
        assert set(obs["agent"]) <= {0, 1}
        done += pool.act(random_actions(obs, rng))
    assert all(ep["seats"] == table for ep in done)
    counts = pool.habits()
    assert set(counts) == {"rescue", "burn", "diablerie", "keep", "reaction"}
    assert all(0 <= taken <= offered for offered, taken in counts.values())
    assert sum(offered for offered, _ in counts.values()) > 0
    assert all(v == (0, 0) for v in pool.habits().values())
    with pytest.raises(ValueError):
        pool.queue([{"seats": ["net:0", "net:x+habits", "net:1", "net:1"]}])


def test_a_pool_without_refill_ends_with_its_queue():
    """`refill=False`: every queued table played once, no game after; the
    pool's slots leave as their games end."""
    tables = [{"seats": ["net:0", "aggro", "wall", "aggro"]}] * 6
    pool = zvtes_py.GamePool(6, tables[0]["seats"], seed=3, tables=tables, refill=False)
    rng = np.random.default_rng(3)
    done = []
    while pool.n_games:
        obs = pool.observe()
        assert len(obs["opt_n"]) == pool.n_games
        done += pool.act(random_actions(obs, rng))
    assert sorted(ep["game"] for ep in done) == list(range(6))


def test_tables_start_from_an_owner_game():
    """A queued `start`: the game replayed to one of its decisions (past the
    opening), every seat played from there; episodes say which."""
    text = open(OWNER_GAME).read()
    pool = zvtes_py.GamePool(4, ["policy"] * 4, seed=9, replays=[text])
    # 368 of its 369 decisions taken: one pass of a block window its engine
    # reopened (before rules-qa 82.1) is read past.
    assert pool.starts == [368]
    pool.queue([{"seats": ["aggro", "net:0", "wall", "aggro"], "start": 0}] * 8)
    rng = np.random.default_rng(9)
    done = []
    while len(done) < 8:
        done += pool.act(random_actions(pool.observe(), rng))
    started = [ep for ep in done if "start" in ep]
    assert started and all(ep["start"][0] == 0 and 368 // 5 <= ep["start"][1] < 368 for ep in started)
    assert all(ep["decks"] == [] for ep in started)
    with pytest.raises(ValueError):
        pool.queue([{"seats": ["net:0"] * 5, "start": 0}])
    with pytest.raises(ValueError):
        pool.queue([{"seats": ["net:0"] * 4, "start": 1}])


def test_a_seat_given_a_deck_keeps_it():
    """`decks` with None entries: the seats given one keep it, the others
    are drawn."""
    pool = zvtes_py.GamePool(4, ["policy"] * 4, seed=5, decks=list(range(14)))
    pool.queue([{"seats": ["net:0", "random", "random", "random"], "decks": [None, 12, None, None]}] * 8)
    rng = np.random.default_rng(5)
    done = []
    while len(done) < 4:
        # The pool's first games (dealt as it is made) are its default table.
        done += [ep for ep in pool.act(random_actions(pool.observe(), rng)) if ep["seats"][1] == "random"]
    for ep in done:
        assert ep["decks"][1] == 12
    assert len({ep["decks"][0] for ep in done}) > 1, "the others drawn"


def test_mixed_v8_v7_teacher_and_sidecar():
    """Mixed `obs=8` learner vs `obs=7` frozen opponent, cross-obs
    `observe_teacher(obs=7)`, `sidecar_targets`, `critic_obs=8` override, and
    `oust_order`."""
    pool = zvtes_py.GamePool(
        8,
        ["net:0", "net:1", "net:0", "net:1"],
        seed=17,
        obs=8,
        net_obs=[(1, 7)],
        teacher_obs=7,
    )
    rng = np.random.default_rng(17)
    seen_oust_order = 0
    seen_teacher = 0
    for _ in range(300):
        obs = pool.observe()
        assert "opt_bias" not in obs and "ctx" not in obs
        for i in range(len(obs["tok_n"])):
            assert obs["seat_ctx"][i].shape == (5, 74)
            assert obs["obs_mech"][i].shape == (5, 117)
        t_obs = pool.observe_teacher(0)
        if len(t_obs["idx"]) > 0:
            seen_teacher += 1
            assert "opt_bias" not in t_obs and "ctx" not in t_obs
            assert not (t_obs["obs_mech"][..., 108:] != 0).any(), "teacher V7 zeros V8 obs_mech[108..]"
            tgts = pool.sidecar_targets(t_obs["idx"].tolist())
            assert tgts["opp_deck"].shape == (len(t_obs["idx"]), 5, 40)
            assert tgts["opp_hand"].shape == (len(t_obs["idx"]), 5, 8)
            assert tgts["seat_alive"].shape == (len(t_obs["idx"]), 5)
            assert (tgts["opp_deck"][:, 1:].sum(axis=-1) > 0).any()
        for ep in pool.act(random_actions(obs, rng)):
            if not ep["truncated"] and ep.get("oust_order"):
                seen_oust_order += 1
    assert seen_teacher > 0
    assert seen_oust_order > 0, "finished games must report oust_order"

    cpool = zvtes_py.GamePool(4, ["net:0"] * 4, seed=19, obs=7, critic=True, critic_obs=8)
    crng = np.random.default_rng(19)
    seen_critic_ash = 0
    for _ in range(120):
        cobs = cpool.observe()
        assert cobs["critic_seat_ctx"].shape == (4, 5, 74)
        assert cobs["critic_obs_mech"].shape == (4, 5, 117)
        assert not (cobs["critic_tok_ids"][..., 0] == 9).any(), "ash pooled out of attention"
        seen_critic_ash += int(cobs["critic_ash_n"].sum())
        if seen_critic_ash > 0:
            break
        cpool.act(random_actions(cobs, crng))
    assert seen_critic_ash > 0, "ash cards appeared and were pooled into critic_ash_ids"


def test_sidecar_targets_randomize_critic_rotates_live_viewers():
    pool = zvtes_py.GamePool(8, ["net:0"] * 4, seed=23, obs=7, critic=True)
    obs = pool.observe()
    seen_non_deciding = 0
    for _ in range(12):
        tgts = pool.sidecar_targets(list(range(8)), randomize_critic=True)
        assert tgts["critic_seat"].shape == (8,)
        assert tgts["critic_tok_ids"].shape[0] == 8
        assert tgts["critic_seat_ctx"].shape == (8, 5, 74)
        assert tgts["critic_obs_mech"].shape == (8, 5, 117)
        for j in range(8):
            cs = int(tgts["critic_seat"][j])
            assert 0 <= cs < int(obs["n_seats"][j])
            if cs != int(obs["seat"][j]):
                seen_non_deciding += 1
    assert seen_non_deciding > 0, "randomize_critic rotates viewers beyond req.seat"


def test_critic_agents_skips_non_learner_critic_encoding():
    seats = ["net:0", "net:1", "net:0", "net:1"]
    p_all = zvtes_py.GamePool(8, seats, seed=29, rotate=True, obs=8, critic=True)
    p_filt = zvtes_py.GamePool(8, seats, seed=29, rotate=True, obs=8, critic=True, critic_agents=[0])
    rng = np.random.default_rng(29)
    seen_learner = seen_other = 0
    for _ in range(40):
        o_all = p_all.observe()
        o_filt = p_filt.observe()
        assert np.array_equal(o_all["agent"], o_filt["agent"])
        for i, agent in enumerate(o_all["agent"]):
            if agent == 0:
                seen_learner += 1
                ct = int(o_all["critic_tok_n"][i])
                ck = int(o_all["critic_deck_n"][i])
                ca = int(o_all["critic_ash_n"][i])
                assert int(o_filt["critic_tok_n"][i]) == ct and ct > 0
                assert int(o_filt["critic_deck_n"][i]) == ck
                assert int(o_filt["critic_ash_n"][i]) == ca
                assert np.array_equal(o_filt["critic_tok_ids"][i, :ct], o_all["critic_tok_ids"][i, :ct])
                assert np.array_equal(o_filt["critic_tok_f"][i, :ct], o_all["critic_tok_f"][i, :ct])
                assert np.array_equal(o_filt["critic_seat_ctx"][i], o_all["critic_seat_ctx"][i])
                assert np.array_equal(o_filt["critic_obs_mech"][i], o_all["critic_obs_mech"][i])
            else:
                seen_other += 1
                assert int(o_filt["critic_tok_n"][i]) == 0
                assert int(o_filt["critic_deck_n"][i]) == 0
                assert int(o_filt["critic_ash_n"][i]) == 0
        acts = random_actions(o_all, rng)
        p_all.act(acts)
        p_filt.act(acts)
    assert seen_learner > 0 and seen_other > 0


def test_sidecar_targets_parallel_matches_deterministically():
    p1 = zvtes_py.GamePool(8, ["net:0"] * 4, seed=31, obs=8, critic=True)
    p2 = zvtes_py.GamePool(8, ["net:0"] * 4, seed=31, obs=8, critic=True)
    rng = np.random.default_rng(31)
    for _ in range(10):
        acts = random_actions(p1.observe(), rng)
        p1.act(acts)
        p2.act(acts)
    t1 = p1.sidecar_targets(list(range(8)), randomize_critic=True)
    t2 = p2.sidecar_targets(list(range(8)), randomize_critic=True)
    for k in ("opp_deck", "opp_hand", "seat_alive", "critic_seat", "critic_tok_n", "critic_tok_ids", "critic_tok_f"):
        assert np.array_equal(t1[k], t2[k]), k
