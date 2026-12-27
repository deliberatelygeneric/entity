import copy
import dataclasses
import json
import os
import pathlib
import pickle
import random
import re
import signal
import threading
from datetime import datetime, timedelta, timezone

import pytest

import entityid
from entityid import DEFAULT_EPOCH, MAX_VALUE, Entity, EntityError

VECTORS = json.loads(
    (pathlib.Path(__file__).resolve().parents[2] / "spec" / "vectors.json").read_text()
)


# --------------------------------------------------------------------------- #
# Shared cross-language vectors
# --------------------------------------------------------------------------- #


@pytest.mark.parametrize("v", VECTORS["valid"], ids=lambda v: v["id"])
def test_valid_vectors_parse(v):
    p = entityid.parse(v["id"])
    assert p.prefix == v["prefix"]
    assert p.value == int(v["value"])
    assert p.timestamp == v["timestamp"]
    assert p.node == v["node"]
    assert p.sequence == v["sequence"]
    assert p.secret == v["secret"]
    assert entityid.is_valid(v["id"])
    assert entityid.is_valid(v["id"], v["prefix"])
    assert not entityid.is_valid(v["id"], "other")


@pytest.mark.parametrize("v", [v for v in VECTORS["valid"] if not v["secret"]], ids=lambda v: v["id"])
def test_valid_vectors_encode(v):
    assert entityid.encode(v["prefix"], int(v["value"])) == v["id"]


@pytest.mark.parametrize("v", [v for v in VECTORS["valid"] if not v["secret"]], ids=lambda v: v["id"])
def test_decode_is_the_inverse_of_encode(v):
    assert entityid.decode(v["prefix"], v["id"]) == int(v["value"])


@pytest.mark.parametrize("v", VECTORS["decode_errors"], ids=lambda v: v["reason"])
def test_decode_error_vectors(v):
    with pytest.raises(EntityError) as err:
        entityid.decode(v["prefix"], v["id"])
    assert err.value.code == v["error"]
    assert "0JEZkG9znA" not in str(err.value), "the error leaks the ID"


@pytest.mark.parametrize("prefix, id, code", [(None, "user_0JEZkG9znAe", "invalid_prefix"), ("user", None, "invalid_id")])
def test_decode_rejects_non_strings(prefix, id, code):
    with pytest.raises(EntityError) as err:
        entityid.decode(prefix, id)
    assert err.value.code == code


@pytest.mark.parametrize("s", VECTORS["invalid"])
def test_invalid_vectors(s):
    with pytest.raises(EntityError) as err:
        entityid.parse(s)
    assert "0123456789ABCDEFGHIJ" not in str(err.value), "the error leaks the secret part"
    assert not entityid.is_valid(s)


@pytest.mark.parametrize("prefix", VECTORS["invalid_prefixes"])
def test_invalid_prefixes(prefix):
    g = Entity(node=0)
    with pytest.raises(EntityError):
        g.generate(prefix)
    with pytest.raises(EntityError):
        g.secret(prefix)
    with pytest.raises(EntityError):
        entityid.encode(prefix, 1)


@pytest.mark.parametrize("v", VECTORS["base62"], ids=lambda v: v["value"])
def test_base62_vectors(v):
    assert entityid.encode("x", int(v["value"])) == "x_" + v["encoded"]
    assert entityid.parse("x_" + v["encoded"]).value == int(v["value"])


@pytest.mark.parametrize("v", VECTORS["first_ids"], ids=lambda v: str(v["timestamp"]))
def test_first_id_vectors(v):
    value = entityid.first_id_at(v["timestamp"])
    assert value == int(v["value"])
    p = entityid.parse(entityid.encode("x", value))
    assert (p.timestamp, p.node, p.sequence) == (v["timestamp"], 0, 0)
    assert entityid.first_id_at(p.datetime) == value


@pytest.mark.parametrize("ms", VECTORS["invalid_timestamps"])
def test_invalid_timestamp_vectors(ms):
    with pytest.raises(EntityError):
        entityid.first_id_at(ms)


def test_generation_vector():
    gen = VECTORS["generation"]
    ticks, starts = iter(gen["clock"]), iter(gen["sequence_starts"])
    g = Entity(node=gen["node"], clock=lambda: next(ticks), sequence_start=lambda: next(starts))
    assert [str(g.next_id()) for _ in gen["clock"]] == gen["values"]
    assert next(starts, None) is None  # each start drawn exactly once per new millisecond


# --------------------------------------------------------------------------- #
# Generator behaviour
# --------------------------------------------------------------------------- #


def fixed(ms):
    return lambda: ms


def zero():
    return 0


def test_generate_shape():
    id_ = entityid.generate("user")
    prefix, body = id_.rsplit("_", 1)
    assert prefix == "user"
    assert len(body) == 11
    assert all(c in entityid.ALPHABET for c in body)


def test_secret_shape_and_randomness():
    a, b = entityid.secret("api_key"), entityid.secret("api_key")
    assert a != b
    assert len(a) == len("api_key_") + 33
    p = entityid.parse(a)
    assert p.prefix == "api_key" and p.secret
    assert a[-22:] != b[-22:]


def test_secret_alphabet_is_uniformish():
    counts = dict.fromkeys(entityid.ALPHABET, 0)
    for _ in range(3000):
        for c in entityid.secret("k")[-22:]:
            counts[c] += 1
    expected = 3000 * 22 / 62
    assert all(0.8 * expected < n < 1.2 * expected for n in counts.values())


def test_parse_fields_roundtrip():
    now = DEFAULT_EPOCH + 1234567
    g = Entity(node=77, clock=fixed(now), sequence_start=zero)
    p = g.parse(g.generate("order"))
    assert (p.prefix, p.timestamp, p.node, p.sequence, p.secret) == ("order", now, 77, 0, False)
    assert p.datetime == datetime.fromtimestamp(now / 1000, tz=timezone.utc)


def test_sequence_increments_within_millisecond():
    g = Entity(node=1, clock=fixed(DEFAULT_EPOCH + 5), sequence_start=zero)
    seqs = [g.next_id() & 4095 for _ in range(10)]
    assert seqs == list(range(10))


def test_sequence_overflow_borrows_next_millisecond_without_blocking():
    g = Entity(node=1, clock=fixed(DEFAULT_EPOCH + 5), sequence_start=zero)
    ids = [g.next_id() for _ in range(4096 * 3 + 1)]
    assert ids == sorted(ids) and len(set(ids)) == len(ids)
    last = g.parse(entityid.encode("x", ids[-1]))
    assert last.timestamp == DEFAULT_EPOCH + 8 and last.sequence == 0


def stepping_clock(start=DEFAULT_EPOCH):
    t = [start]

    def clock():
        t[0] += 1
        return t[0]

    return clock


def test_sequence_starts_randomly_in_each_new_millisecond():
    g = Entity(node=1, clock=stepping_clock())
    starts = [g.next_id() & 4095 for _ in range(4000)]
    assert len(set(starts)) > 2000  # ~2,500 distinct values expected out of 4,096
    assert min(starts) < 200 and max(starts) > 3900


def test_sequence_start_is_drawn_only_when_the_clock_moves_on():
    calls = []

    def start():
        calls.append(1)
        return 100

    ms = [DEFAULT_EPOCH + 1]
    g = Entity(node=1, clock=lambda: ms[0], sequence_start=start)
    assert [g.next_id() & 4095 for _ in range(3)] == [100, 101, 102]
    ms[0] -= 1  # clock goes backwards: no new draw
    g.next_id()
    ms[0] += 2  # new millisecond: one new draw
    g.next_id()
    assert len(calls) == 2


def test_borrowed_millisecond_starts_at_zero():
    g = Entity(node=1, clock=fixed(DEFAULT_EPOCH + 5), sequence_start=lambda: 4095)
    first, borrowed = g.next_id(), g.next_id()
    assert first & 4095 == 4095
    assert borrowed >> 22 == 6 and borrowed & 4095 == 0


def test_sequence_start_uses_low_12_bits():
    g = Entity(node=1, clock=fixed(DEFAULT_EPOCH + 5), sequence_start=lambda: 4096 * 3 + 42)
    assert g.next_id() & 4095 == 42


def test_generators_sharing_a_node_rarely_collide():
    a = Entity(node=5, clock=stepping_clock())
    b = Entity(node=5, clock=stepping_clock())
    same = sum(a.next_id() == b.next_id() for _ in range(4096 * 5))
    assert same < 30  # ~5 expected; without random starts all 20,480 would collide


def test_generators_with_one_node_never_repeat_each_other():
    a, b = Entity(node=7), Entity(node=7)
    ids = [g.next_id() for _ in range(20_000) for g in (a, b)]
    assert ids == sorted(set(ids))
    # A generator with its own clock or start keeps to itself, so tests stay predictable.
    fixed_ids = [Entity(node=7, clock=fixed(DEFAULT_EPOCH), sequence_start=zero).next_id() for _ in range(2)]
    assert fixed_ids == [7 << 12] * 2


def test_threads_with_their_own_generators_never_share_an_id():
    found = []
    threads = [
        threading.Thread(target=lambda: found.append([g.next_id() for _ in range(5000)]))
        for g in (Entity(node=8) for _ in range(8))
    ]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    assert len({id for ids in found for id in ids}) == 40_000


def test_every_millisecond_reads_fresh_random_bytes(monkeypatch):
    # State kept in memory would be repeated by every process restored from one snapshot.
    g = Entity(node=1, clock=stepping_clock())
    g.next_id()
    monkeypatch.setattr(os, "urandom", lambda n: b"\x0a\xbc"[:n])
    assert [g.next_id() & 4095 for _ in range(3)] == [0xABC] * 3


def test_each_generator_has_its_own_random_stream():
    a = Entity(node=1, clock=stepping_clock())
    b = Entity(node=1, clock=stepping_clock())
    assert [a.next_id() for _ in range(50)] != [b.next_id() for _ in range(50)]


@pytest.mark.skipif(not hasattr(os, "fork"), reason="needs os.fork")
@pytest.mark.parametrize("explicit_node", [False, True])
def test_forked_child_redraws_random_node_and_sequence(monkeypatch, explicit_node):
    monkeypatch.delenv("ENTITY_NODE_ID", raising=False)
    g = Entity(node=3) if explicit_node else Entity()
    clock = stepping_clock()
    g._clock = clock
    parent_node = g.node
    read, write = os.pipe()
    pid = os.fork()
    if pid == 0:  # child
        os.close(read)
        ids = [g.next_id() for _ in range(20)]
        os.write(write, json.dumps({"node": g.node, "ids": ids}).encode())
        os._exit(0)
    os.close(write)
    with os.fdopen(read) as f:
        child = json.loads(f.read())
    os.waitpid(pid, 0)
    parent_ids = [g.next_id() for _ in range(20)]
    if explicit_node:
        assert child["node"] == parent_node == 3  # explicit nodes are never changed
    assert child["ids"] != parent_ids


def test_strictly_monotonic_and_sortable_strings():
    g = Entity(node=3)
    ids = [g.generate("evt") for _ in range(20000)]
    assert len(set(ids)) == len(ids)
    assert ids == sorted(ids)


def test_thread_safety():
    g = Entity(node=9)
    out, lock = [], threading.Lock()

    def work():
        local = [g.next_id() for _ in range(5000)]
        with lock:
            out.extend(local)

    threads = [threading.Thread(target=work) for _ in range(8)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    assert len(set(out)) == 40000


def test_custom_epoch():
    epoch = 1_600_000_000_000
    g = Entity(node=0, epoch=epoch, clock=fixed(epoch + 42))
    id_ = g.generate("u")
    assert g.parse(id_).timestamp == epoch + 42
    assert entityid.parse(id_).timestamp == DEFAULT_EPOCH + 42  # default epoch differs


def test_first_id_at_uses_the_generators_epoch():
    g = Entity(node=1, epoch=1000, clock=lambda: 1005, sequence_start=lambda: 0)
    assert g.first_id_at(1005) == 5 << 22
    assert g.first_id_at(1005) <= g.next_id() < g.first_id_at(1006)
    with pytest.raises(EntityError):
        g.first_id_at(999)


def test_first_id_at_datetimes():
    when = datetime(2026, 1, 1, 0, 0, 0, 1999, tzinfo=timezone.utc)
    assert entityid.first_id_at(when) == entityid.first_id_at(1767225600001)  # floored
    assert entityid.first_id_at(when.astimezone(timezone(timedelta(hours=9)))) == entityid.first_id_at(when)


@pytest.mark.parametrize("when", [datetime(2026, 1, 1), 1767225600000.0, float("nan"), "2026-01-01", None, True])
def test_first_id_at_rejects_ambiguous_times(when):
    with pytest.raises(EntityError):
        entityid.first_id_at(when)


def test_clock_before_epoch():
    g = Entity(node=0, clock=fixed(DEFAULT_EPOCH - 1))
    with pytest.raises(EntityError):
        g.next_id()


def test_timestamp_exhaustion():
    g = Entity(node=0, clock=fixed(DEFAULT_EPOCH + (1 << 41)))
    with pytest.raises(EntityError):
        g.next_id()
    ok = Entity(node=0, clock=fixed(DEFAULT_EPOCH + (1 << 41) - 1))
    assert ok.next_id() >> 22 == (1 << 41) - 1


@pytest.mark.parametrize("node", [-1, 1024, 1.5, "1", True])
def test_bad_node(node):
    with pytest.raises(EntityError):
        Entity(node=node)


@pytest.mark.parametrize("epoch", [-1, 1.0, "0", None])
def test_bad_epoch(epoch):
    with pytest.raises(EntityError):
        Entity(node=0, epoch=epoch)


def test_node_from_env(monkeypatch):
    monkeypatch.setenv("ENTITY_NODE_ID", "321")
    assert Entity().node == 321
    assert Entity(node=4).node == 4  # explicit wins


@pytest.mark.parametrize("raw", ["1024", "-1", "abc", "1.5", "\u00b2"])
def test_bad_node_env(monkeypatch, raw):
    monkeypatch.setenv("ENTITY_NODE_ID", raw)
    with pytest.raises(EntityError):
        Entity()


def test_random_node_in_range(monkeypatch):
    monkeypatch.delenv("ENTITY_NODE_ID", raising=False)
    assert all(0 <= Entity().node <= 1023 for _ in range(100))


@pytest.mark.parametrize("value", [-1, MAX_VALUE + 1, 1.0, "1", True])
def test_encode_rejects_bad_values(value):
    with pytest.raises(EntityError):
        entityid.encode("x", value)


def test_parse_rejects_non_string():
    with pytest.raises(EntityError):
        entityid.parse(123)  # type: ignore[arg-type]
    assert not entityid.is_valid(None)  # type: ignore[arg-type]


def test_next_id_fits_signed_bigint():
    v = entityid.next_id()
    assert 0 < v <= MAX_VALUE


def test_generators_cannot_be_copied():
    g = Entity(node=1)
    for duplicate in (copy.copy, copy.deepcopy, pickle.dumps):
        with pytest.raises(TypeError, match="can't be copied"):
            duplicate(g)


def test_fractional_and_bad_clocks():
    assert Entity(node=1, clock=lambda: DEFAULT_EPOCH + 5.9).next_id() >> 22 == 5
    for bad in (None, "1", float("nan"), float("inf")):
        with pytest.raises(EntityError):
            Entity(node=1, clock=lambda: bad).next_id()


@pytest.mark.skipif(not hasattr(os, "fork"), reason="needs fork")
def test_fork_while_the_default_generator_is_being_created(monkeypatch):
    monkeypatch.setattr(entityid, "_default", None)
    with entityid._default_lock:  # as if another thread were creating it
        pid = os.fork()
        if pid == 0:
            signal.alarm(5)
            entityid.generate("user")
            os._exit(0)
        assert os.waitpid(pid, 0)[1] == 0


@pytest.mark.parametrize(
    ("code", "call"),
    [
        ("invalid_prefix", lambda: entityid.generate("User")),
        ("invalid_id", lambda: entityid.parse("nope")),
        ("invalid_value", lambda: entityid.encode("user", -1)),
        ("invalid_value", lambda: entityid.first_id_at(0)),
        ("invalid_node", lambda: Entity(node=-1)),
        ("invalid_epoch", lambda: Entity(node=0, epoch=-1)),
        ("clock_before_epoch", lambda: Entity(node=0, clock=lambda: 0).next_id()),
        ("exhausted", lambda: Entity(node=0, clock=lambda: DEFAULT_EPOCH + (1 << 41)).next_id()),
    ],
)
def test_error_codes(code, call):
    with pytest.raises(EntityError) as err:
        call()
    assert err.value.code == code
    assert pickle.loads(pickle.dumps(err.value)).code == code


def test_huge_integers_raise_entity_error():
    huge = 10**5000
    for call in (
        lambda: entityid.encode("a", huge),
        lambda: entityid.first_id_at(huge),
        lambda: Entity(node=huge),
        lambda: Entity(node=1, clock=lambda: huge).next_id(),
    ):
        with pytest.raises(EntityError):
            call()


def test_error_is_value_error():
    assert issubclass(EntityError, ValueError)


@pytest.mark.parametrize(
    "options", [{"clock": 5}, {"sequence_start": 5}, {"sequence_start": lambda: 1.5}, {"sequence_start": lambda: None}]
)
def test_bad_clock_or_sequence_start(options):
    with pytest.raises(EntityError) as err:
        Entity(node=1, **options).next_id()
    assert err.value.code == "invalid_value"


# --------------------------------------------------------------------------- #
# The fast paths against slow, obvious ones
# --------------------------------------------------------------------------- #


def reference_encode(value):
    body = ""
    for _ in range(11):
        value, digit = divmod(value, 62)
        body = entityid.ALPHABET[digit] + body
    return body


def reference_parse(id_):
    m = re.fullmatch(r"(.*)_([0-9A-Za-z]{11})([0-9A-Za-z]{22})?", id_, re.S)
    if not m or len(m[1]) > 32 or not re.fullmatch(r"[a-z][a-z0-9]*(_[a-z0-9]+)*", m[1]):
        return None
    value = 0
    for c in m[2]:
        value = value * 62 + entityid.ALPHABET.index(c)
    if value > MAX_VALUE:
        return None
    return entityid.Parsed(
        prefix=m[1],
        value=value,
        timestamp=(value >> 22) + DEFAULT_EPOCH,
        node=(value >> 12) & 1023,
        sequence=value & 4095,
        secret=m[3] is not None,
    )


def test_encode_agrees_with_reference():
    rng = random.Random(1)
    for _ in range(10_000):
        value = rng.getrandbits(rng.randint(1, 63))
        assert entityid.encode("x", value) == "x_" + reference_encode(value)


def test_parse_agrees_with_reference_on_damaged_ids():
    rng = random.Random(1)
    chars = entityid.ALPHABET + "_-!\u00e9\n "
    rejected = 0
    for _ in range(20_000):
        # 0-B as the first digit straddles the largest value, "AzL8n0Y58m7".
        body = rng.choice(entityid.ALPHABET[:12]) + "".join(rng.choices(entityid.ALPHABET, k=rng.choice((10, 32))))
        id_ = rng.choice(("a", "user", "api_key", "a" * 32)) + "_" + body
        for _ in range(rng.randrange(3)):
            at = rng.randrange(len(id_))
            id_ = id_[:at] + rng.choice((rng.choice(chars), rng.choice(chars), "")) + id_[at + rng.randrange(2) :]
        expected = reference_parse(id_)
        assert entityid.is_valid(id_) is (expected is not None), id_
        if expected is not None:
            assert entityid.parse(id_) == expected
        else:
            rejected += 1
            with pytest.raises(EntityError):
                entityid.parse(id_)
    assert 4_000 < rejected < 16_000


def test_parsed_is_an_ordinary_frozen_dataclass():
    p = entityid.parse("user_0JEZkG9znAe")
    with pytest.raises(dataclasses.FrozenInstanceError):
        p.node = 1
    assert dataclasses.replace(p, node=1).node == 1
    assert pickle.loads(pickle.dumps(p)) == copy.deepcopy(p) == p
    assert hash(copy.copy(p)) == hash(p)
