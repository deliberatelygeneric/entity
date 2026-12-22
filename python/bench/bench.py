"""Tiny micro-benchmark: `python bench/bench.py`, with the package installed."""

import platform
import timeit

import entityid

gen = entityid.Entity(node=1)
value = gen.next_id()
normal = gen.generate("user")
secret = gen.secret("api_key")

CASES = {
    "generate": lambda: entityid.generate("user"),
    "secret": lambda: entityid.secret("api_key"),
    "next_id": lambda: entityid.next_id(),
    "encode": lambda: entityid.encode("user", value),
    "parse": lambda: entityid.parse(normal),
    "parse (secret)": lambda: entityid.parse(secret),
    "is_valid": lambda: entityid.is_valid(normal),
    "is_valid (malformed)": lambda: entityid.is_valid("user_0JEZkG9zn!e"),
}

print(f"Python {platform.python_version()}, entityid {entityid.__version__}")
for name, call in CASES.items():
    # The fastest of several runs is the one least disturbed by other programs.
    best = min(timeit.repeat(call, number=50_000, repeat=9)) / 50_000
    print(f"{name:<22}{best * 1e6:6.2f} µs")
