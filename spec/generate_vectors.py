"""Regenerate spec/vectors.json from the Python reference implementation.

Usage: python3 spec/generate_vectors.py
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "python", "src"))

import entityid  # noqa: E402
from entityid import DEFAULT_EPOCH, MAX_VALUE, encode, parse  # noqa: E402


def compose(ts: int, node: int, seq: int) -> int:
    return (ts << 22) | (node << 12) | seq


cases = [
    ("user", compose(0, 0, 0)),
    ("user", compose(0, 0, 1)),
    ("user", compose(1, 0, 0)),
    ("acct", compose(1, 1, 1)),
    ("org", compose(31_536_000_000, 7, 42)),
    ("sk_live", compose(123_456_789, 1023, 4095)),
    ("a", compose((1 << 41) - 1, 1023, 4095)),
    ("x9", compose(86_400_000, 512, 2048)),
    ("invoice_line", 1),
    ("abcdefghijklmnopqrstuvwxyz012345", compose(60_000, 3, 3)),
    ("v2_api_key", 61),
    ("v2_api_key", 62),
    ("v2_api_key", 3843),
    ("v2_api_key", 3844),
]

valid = []
for prefix, value in cases:
    id_ = encode(prefix, value)
    p = parse(id_)
    valid.append(
        {
            "id": id_,
            "prefix": prefix,
            "value": str(value),
            "timestamp": p.timestamp,
            "node": p.node,
            "sequence": p.sequence,
            "secret": False,
        }
    )

# Secret IDs: a fixed (non-random) secret part, so parsing is reproducible.
for prefix, value, tail in [
    ("sk", compose(5_000, 9, 9), "0123456789ABCDEFGHIJKL"),
    ("sk_test", compose(10, 1, 2), "zzzzzzzzzzzzzzzzzzzzzz"),
]:
    id_ = f"{encode(prefix, value)}{tail}"
    p = parse(id_)
    assert p.secret
    valid.append(
        {
            "id": id_,
            "prefix": prefix,
            "value": str(value),
            "timestamp": p.timestamp,
            "node": p.node,
            "sequence": p.sequence,
            "secret": True,
        }
    )

base = encode("user", 0)[5:]
invalid = [
    "",
    "user",
    "user_",
    "_00000000000",
    "user00000000000",
    "User_00000000000",
    "1user_00000000000",
    "us-er_00000000000",
    "user__00000000000",
    "_user_00000000000",
    "user_0000000000",
    "user_000000000000",
    "user_0000000000-",
    "user_0000000000_",
    "user_0000000000=",
    "user_00000 00000",
    "user_AzL8n0Y58m8",
    "user_AzL8n0Y58m8" + "0123456789ABCDEFGHIJKL",  # a secret can overflow too
    "user_zzzzzzzzzzz",
    "user_LygHa16AHYF",
    "user_" + base + "0123456789ABCDEFGHIJK",
    "user_" + base + "0123456789ABCDEFGHIJKLM",
    "user_" + base + "0123456789ABCDEFGHIJK-",
    "abcdefghijklmnopqrstuvwxyz0123456_00000000000",
    "user_0000000000\u00e9",
    "user_0000000000\u0660",  # a digit, but not an ASCII one
    "\u00fcser_00000000000",
    "user_00000000000\n",
    # Text after a secret: everything before the last underscore, the secret
    # included, sits where the prefix belongs. Errors must not echo it.
    "api_key_" + base + "0123456789ABCDEFGHIJKL_x",
    "api_key_" + base + "0123456789ABCDEFGHIJKL_",
]
for s in invalid:
    try:
        parse(s)
    except entityid.EntityError as e:
        assert "0123456789ABCDEFGHIJ" not in str(e), "error message leaks the secret part"
        continue
    raise SystemExit(f"expected invalid: {s!r}")

invalid_prefixes = [
    "",
    "User",
    "USER",
    "1user",
    "_user",
    "user_",
    "us__er",
    "us-er",
    "us er",
    "us.er",
    "user\n",
    "abcdefghijklmnopqrstuvwxyz0123456",
    "\u00fcser",
]

# decode(prefix, id) accepts only a normal ID with exactly that prefix.
# "invalid_prefix" is about the prefix passed in, "invalid_id" about the ID.
key = "0JEZkG9znAe" + "0123456789ABCDEFGHIJKL"
decode_errors = [
    {"reason": reason, "prefix": prefix, "id": id, "error": error}
    for reason, prefix, id, error in [
        ("another type", "user", "order_0JEZkG9znAe", "invalid_id"),
        ("only the start of the prefix", "api", "api_key_0JEZkG9znAe", "invalid_id"),
        ("only the end of the prefix", "key", "api_key_0JEZkG9znAe", "invalid_id"),
        ("more than the prefix", "api_key", "key_0JEZkG9znAe", "invalid_id"),
        ("a secret ID", "api_key", "api_key_" + key, "invalid_id"),
        ("upper case prefix in the ID", "user", "USER_0JEZkG9znAe", "invalid_id"),
        ("no prefix in the ID", "user", "0JEZkG9znAe", "invalid_id"),
        ("empty ID", "user", "", "invalid_id"),
        ("too short", "user", "user_0JEZkG9znA", "invalid_id"),
        ("too long", "user", "user_0JEZkG9znAe0", "invalid_id"),
        ("character outside base62", "user", "user_0JEZkG9znA-", "invalid_id"),
        ("line break after the ID", "user", "user_0JEZkG9znAe\n", "invalid_id"),
        ("value above 2^63 - 1", "user", "user_AzL8n0Y58m8", "invalid_id"),
        ("invalid prefix", "User", "User_0JEZkG9znAe", "invalid_prefix"),
        ("empty prefix", "", "_0JEZkG9znAe", "invalid_prefix"),
        ("prefix with its underscore", "user_", "user_0JEZkG9znAe", "invalid_prefix"),
        ("arguments swapped", "api_key_" + key, "api_key", "invalid_prefix"),
    ]
]
for v in valid:
    if not v["secret"]:
        assert entityid.decode(v["prefix"], v["id"]) == int(v["value"])
for v in decode_errors:
    try:
        entityid.decode(v["prefix"], v["id"])
    except entityid.EntityError as e:
        assert e.code == v["error"], v
        assert "0JEZkG9znA" not in str(e), "error message leaks the ID"
        continue
    raise SystemExit(f"expected decode to fail: {v}")

base62 = [
    {"value": str(v), "encoded": encode("x", v)[2:]}
    for v in [0, 1, 9, 10, 35, 36, 61, 62, 3843, 3844, 2**32, 2**53 - 1, 2**53, 2**62, MAX_VALUE]
]

# The smallest value an ID made in a given Unix millisecond can have.
first_ids = [
    {"timestamp": ms, "value": str(entityid.first_id_at(ms))}
    for ms in [
        DEFAULT_EPOCH,
        DEFAULT_EPOCH + 1,
        1_767_225_600_000,  # 2026-01-01T00:00:00Z
        DEFAULT_EPOCH + (1 << 41) - 1,
    ]
]
invalid_timestamps = [DEFAULT_EPOCH - 1, DEFAULT_EPOCH + (1 << 41), 0, -1]
for ms in invalid_timestamps:
    try:
        entityid.first_id_at(ms)
    except entityid.EntityError:
        continue
    raise SystemExit(f"expected an invalid timestamp: {ms}")

# Generator behaviour: a scripted clock (Unix ms), a scripted sequence-start
# source, and the values they must yield. The starts are consumed only when the
# clock moves on to a new millisecond:
#   ms 10: start 4094 -> 4094, 4095, then overflow borrows ms 11 at sequence 0
#   clock goes back to 9 and 5: stay on ms 11 -> 1, 2
#   ms 11 again: no new draw -> 3
#   ms 12: start 7 -> 7, 8
#   ms 100: start 4095 -> 4095
#   ms 101: start 4096 + 9 (only the low 12 bits count) -> 9
E = DEFAULT_EPOCH
clock = [E + 10, E + 10, E + 10, E + 9, E + 5, E + 11, E + 12, E + 12, E + 100, E + 101]
starts = [4094, 7, 4095, 4096 + 9]
ticks, draws = iter(clock), iter(starts)
g = entityid.Entity(node=5, clock=lambda: next(ticks), sequence_start=lambda: next(draws))
generation = {
    "node": 5,
    "clock": clock,
    "sequence_starts": starts,
    "values": [str(g.next_id()) for _ in clock],
}
assert next(draws, None) is None, "every scripted start must be consumed"

doc = {
    "version": 1,
    "epoch": DEFAULT_EPOCH,
    "max_value": str(MAX_VALUE),
    "valid": valid,
    "invalid": invalid,
    "invalid_prefixes": invalid_prefixes,
    "decode_errors": decode_errors,
    "base62": base62,
    "first_ids": first_ids,
    "invalid_timestamps": invalid_timestamps,
    "generation": generation,
}

with open(os.path.join(HERE, "vectors.json"), "w", encoding="utf-8") as f:
    json.dump(doc, f, indent=2, ensure_ascii=True)
    f.write("\n")
print(f"wrote {len(valid)} valid, {len(invalid)} invalid, {len(base62)} base62 vectors")
