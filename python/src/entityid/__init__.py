"""🧬 Entity — pragmatic, friendly and efficient unique identifiers.

>>> import entityid
>>> entityid.generate("user")          # doctest: +SKIP
'user_0JEZkG9znAe'
"""

from __future__ import annotations

import functools
import math
import os
import random as _random
import re
import secrets as _secrets
import threading
import time
import weakref
from dataclasses import dataclass
from datetime import datetime, timedelta, timezone
from typing import Callable, NoReturn, Optional, Tuple, Union

__all__ = [
    "ALPHABET",
    "DEFAULT_EPOCH",
    "Entity",
    "EntityError",
    "Parsed",
    "encode",
    "first_id_at",
    "generate",
    "is_valid",
    "next_id",
    "parse",
    "secret",
]

__version__ = "1.1.0"

ALPHABET = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz"
DEFAULT_EPOCH = 1_735_689_600_000  # 2025-01-01T00:00:00Z in Unix milliseconds

TIMESTAMP_BITS = 41
NODE_BITS = 10
SEQUENCE_BITS = 12
MAX_TIMESTAMP = (1 << TIMESTAMP_BITS) - 1
MAX_NODE = (1 << NODE_BITS) - 1
MAX_SEQUENCE = (1 << SEQUENCE_BITS) - 1
MAX_VALUE = (1 << 63) - 1

BODY_LENGTH = 11
SECRET_LENGTH = 22
MAX_PREFIX_LENGTH = 32

_PREFIX_RE = re.compile(r"[a-z][a-z0-9]*(?:_[a-z0-9]+)*")
_BODY_RE = re.compile(rf"[0-9A-Za-z]{{{BODY_LENGTH}}}(?:[0-9A-Za-z]{{{SECRET_LENGTH}}})?")
_INDEX = {c: i for i, c in enumerate(ALPHABET)}
_PAIRS = [a + b for a in ALPHABET for b in ALPHABET]  # two digits at a time: 62 * 62 = 3844
# Random bytes to characters: 248 = 62 * 4, so dropping bytes >= 248 avoids modulo bias.
_BYTE_CHARS = bytes(ord(ALPHABET[b % 62]) for b in range(256))
_REJECTED_BYTES = bytes(range(248, 256))


class EntityError(ValueError):
    """Raised for invalid prefixes, malformed IDs and generator failures.

    ``code`` says which kind: ``invalid_prefix``, ``invalid_id``,
    ``invalid_value``, ``invalid_node``, ``invalid_epoch``,
    ``clock_before_epoch`` or ``exhausted``.
    """

    def __init__(self, message: str, code: str = "invalid_id") -> None:
        super().__init__(message)
        self.code = code


@dataclass(frozen=True)
class Parsed:
    """The decoded parts of an Entity ID."""

    prefix: str
    value: int
    timestamp: int  # Unix milliseconds
    node: int
    sequence: int
    secret: bool

    @property
    def datetime(self) -> datetime:
        """Creation time as a timezone-aware UTC datetime."""
        return datetime.fromtimestamp(self.timestamp / 1000, tz=timezone.utc)


# --------------------------------------------------------------------------- #
# Encoding helpers
# --------------------------------------------------------------------------- #


def _valid_prefix(prefix: str) -> bool:
    return (
        isinstance(prefix, str)
        and 0 < len(prefix) <= MAX_PREFIX_LENGTH
        and _PREFIX_RE.fullmatch(prefix) is not None
    )


def _check_prefix(prefix: str) -> None:
    if not _valid_prefix(prefix):
        raise EntityError(f"invalid prefix: {prefix!r}", "invalid_prefix")


def _encode62(value: int) -> str:
    value, e = divmod(value, 3844)
    value, d = divmod(value, 3844)
    value, c = divmod(value, 3844)
    value, b = divmod(value, 3844)
    first, a = divmod(value, 3844)
    return ALPHABET[first] + _PAIRS[a] + _PAIRS[b] + _PAIRS[c] + _PAIRS[d] + _PAIRS[e]


def _show(value: object) -> str:
    try:
        return repr(value)
    except ValueError:  # Python won't print integers above 4,300 digits
        return "a huge integer"


def _decode62(body: str) -> int:
    value = 0
    for c in body:
        value = value * 62 + _INDEX[c]
    if value > MAX_VALUE:
        raise EntityError("ID value overflows 63 bits")
    return value


def _random62(length: int) -> str:
    out = b""
    while len(out) < length:
        out += _secrets.token_bytes(length + 10).translate(_BYTE_CHARS, _REJECTED_BYTES)
    return out[:length].decode("ascii")


def encode(prefix: str, value: int) -> str:
    """Render a stored 63-bit integer as an Entity ID string."""
    _check_prefix(prefix)
    if isinstance(value, bool) or not isinstance(value, int) or not 0 <= value <= MAX_VALUE:
        raise EntityError(f"value out of range: {_show(value)}", "invalid_value")
    return f"{prefix}_{_encode62(value)}"


def _decode(id: str) -> Tuple[str, int, bool]:
    """Split and check an ID, returning its prefix, value and whether it is a secret."""
    if not isinstance(id, str):
        raise EntityError("ID must be a string")
    prefix, sep, body = id.rpartition("_")
    if not sep:
        raise EntityError("missing prefix separator in ID")
    if not _valid_prefix(prefix):
        # Not echoed: with stray text after a secret ID, this holds the secret.
        raise EntityError("invalid prefix in ID")
    if _BODY_RE.fullmatch(body) is None:
        raise EntityError("invalid length or character in ID")
    return prefix, _decode62(body[:BODY_LENGTH]), len(body) > BODY_LENGTH


def _parse(id: str, epoch: int) -> Parsed:
    prefix, value, is_secret = _decode(id)
    return Parsed(
        prefix=prefix,
        value=value,
        timestamp=(value >> (NODE_BITS + SEQUENCE_BITS)) + epoch,
        node=(value >> SEQUENCE_BITS) & MAX_NODE,
        sequence=value & MAX_SEQUENCE,
        secret=is_secret,
    )


_UNIX_EPOCH = datetime(1970, 1, 1, tzinfo=timezone.utc)


def _first_id_at(when: Union[datetime, int], epoch: int) -> int:
    if isinstance(when, datetime):
        if when.utcoffset() is None:
            raise EntityError("datetime must have a timezone", "invalid_value")
        ms = (when - _UNIX_EPOCH) // timedelta(milliseconds=1)
    elif isinstance(when, int) and not isinstance(when, bool):
        ms = when
    else:
        raise EntityError(f"time must be a datetime or integer Unix milliseconds, got {_show(when)}", "invalid_value")
    if not 0 <= ms - epoch <= MAX_TIMESTAMP:
        raise EntityError(f"time out of range for this epoch: {_show(when)}", "invalid_value")
    return (ms - epoch) << (NODE_BITS + SEQUENCE_BITS)


def _is_valid(id: str, prefix: Optional[str]) -> bool:
    try:
        return _decode(id)[0] == prefix or prefix is None
    except EntityError:
        return False


def _node_from_env() -> Optional[int]:
    raw = os.environ.get("ENTITY_NODE_ID")
    if raw is None or raw == "":
        return None
    if re.fullmatch(r"[0-9]{1,4}", raw) is None or int(raw) > MAX_NODE:
        raise EntityError(f"ENTITY_NODE_ID must be an integer 0-{MAX_NODE}, got {raw!r}", "invalid_node")
    return int(raw)


# --------------------------------------------------------------------------- #
# Generator
# --------------------------------------------------------------------------- #


def _new_sequence_start() -> Callable[[], int]:
    # Sequence starts are not secret, so a fast PRNG is fine. Seeding it from
    # the OS keeps every generator's stream independent.
    rng = _random.Random(_secrets.randbits(64))
    return functools.partial(rng.getrandbits, SEQUENCE_BITS)


def _system_clock() -> int:
    return time.time_ns() // 1_000_000


def _whole_milliseconds(clock: Callable[[], float]) -> Callable[[], int]:
    def read() -> int:
        now = clock()
        try:
            return math.floor(now)
        except (TypeError, ValueError, OverflowError):
            raise EntityError(f"clock returned {_show(now)}, not a time in milliseconds", "invalid_value") from None

    return read


_generators: "weakref.WeakSet[Entity]" = weakref.WeakSet()


class Entity:
    """A thread-safe Entity ID generator.

    :param node: 0-1023. Defaults to ``$ENTITY_NODE_ID`` or a random value.
    :param epoch: Custom epoch in Unix milliseconds.
    :param clock: Callable returning the current Unix time in milliseconds.
        Fractions are floored.
    :param sequence_start: Callable returning where the sequence starts in each
        new millisecond (only the low 12 bits are used). Defaults to a fast
        random generator seeded from the OS. Mainly useful in tests.
    """

    __slots__ = (
        "node",
        "epoch",
        "_clock",
        "_start",
        "_last",
        "_sequence",
        "_lock",
        "_random_node",
        "_random_start",
        "__weakref__",
    )

    def __init__(
        self,
        node: Optional[int] = None,
        epoch: int = DEFAULT_EPOCH,
        clock: Optional[Callable[[], float]] = None,
        sequence_start: Optional[Callable[[], int]] = None,
    ) -> None:
        if node is None:
            node = _node_from_env()
        self._random_node = node is None
        if node is None:
            node = _secrets.randbelow(MAX_NODE + 1)
        if isinstance(node, bool) or not isinstance(node, int) or not 0 <= node <= MAX_NODE:
            raise EntityError(f"node must be an integer 0-{MAX_NODE}, got {_show(node)}", "invalid_node")
        if isinstance(epoch, bool) or not isinstance(epoch, int) or epoch < 0:
            raise EntityError(f"epoch must be a non-negative integer, got {_show(epoch)}", "invalid_epoch")
        self.node = node
        self.epoch = epoch
        self._clock = _system_clock if clock is None else _whole_milliseconds(clock)
        self._random_start = sequence_start is None
        self._start = sequence_start or _new_sequence_start()
        self._last = -1
        self._sequence = 0
        self._lock = threading.Lock()
        _generators.add(self)

    def __reduce__(self) -> NoReturn:  # used by copy, deepcopy and pickle
        raise TypeError("a generator can't be copied: the copy would repeat its IDs")

    def _after_fork(self) -> None:
        # A forked child inherits its parent's random node and PRNG state, so
        # without this every pre-forked worker would make the same IDs.
        self._lock = threading.Lock()
        if self._random_node:
            self.node = _secrets.randbelow(MAX_NODE + 1)
        if self._random_start:
            self._start = _new_sequence_start()

    def next_id(self) -> int:
        """Return the next raw 63-bit integer (ideal for a BIGINT primary key)."""
        with self._lock:
            now = self._clock() - self.epoch
            if now < 0:
                raise EntityError("clock is before the epoch", "clock_before_epoch")
            if now > self._last:
                self._last = now
                self._sequence = self._start() & MAX_SEQUENCE
            else:
                self._sequence += 1
                if self._sequence > MAX_SEQUENCE:
                    self._last += 1
                    self._sequence = 0
            if self._last > MAX_TIMESTAMP:
                raise EntityError("timestamp space exhausted for this epoch", "exhausted")
            return (self._last << 22) | (self.node << 12) | self._sequence

    def generate(self, prefix: str) -> str:
        """Return a new ID such as ``user_0JEZkG9znAe``."""
        _check_prefix(prefix)
        return f"{prefix}_{_encode62(self.next_id())}"

    def secret(self, prefix: str) -> str:
        """Return a new ID with 22 extra random characters (~131 bits)."""
        _check_prefix(prefix)
        return f"{prefix}_{_encode62(self.next_id())}{_random62(SECRET_LENGTH)}"

    def parse(self, id: str) -> Parsed:
        """Decode an ID using this generator's epoch."""
        return _parse(id, self.epoch)

    def is_valid(self, id: str, prefix: Optional[str] = None) -> bool:
        """Like :func:`is_valid`."""
        return _is_valid(id, prefix)

    def first_id_at(self, when: Union[datetime, int]) -> int:
        """Like :func:`first_id_at`, using this generator's epoch."""
        return _first_id_at(when, self.epoch)

    def __repr__(self) -> str:
        return f"Entity(node={self.node}, epoch={self.epoch})"


# --------------------------------------------------------------------------- #
# Module-level convenience API
# --------------------------------------------------------------------------- #

_default: Optional[Entity] = None
_default_lock = threading.Lock()


def _gen() -> Entity:
    global _default
    if _default is None:
        with _default_lock:
            if _default is None:
                _default = Entity()
    return _default


def generate(prefix: str) -> str:
    """Return a new ID from the default generator."""
    return _gen().generate(prefix)


def secret(prefix: str) -> str:
    """Return a new secret ID from the default generator."""
    return _gen().secret(prefix)


def next_id() -> int:
    """Return a new raw integer from the default generator."""
    return _gen().next_id()


def parse(id: str) -> Parsed:
    """Decode an ID using the default epoch."""
    return _parse(id, DEFAULT_EPOCH)


def is_valid(id: str, prefix: Optional[str] = None) -> bool:
    """Return whether ``id`` is well-formed (and has ``prefix``, if given).

    Normal and secret IDs are both valid; check ``parse(id).secret`` where only
    one kind is allowed.
    """
    return _is_valid(id, prefix)


def first_id_at(when: Union[datetime, int]) -> int:
    """Return the smallest integer an ID created at ``when`` could have.

    Use it to query a time range on the primary key::

        WHERE id >= first_id_at(start) AND id < first_id_at(end)

    ``when`` is a timezone-aware datetime or Unix milliseconds, floored to the
    millisecond. A time the default epoch can't represent is an error.
    """
    return _first_id_at(when, DEFAULT_EPOCH)


def _reinit_after_fork() -> None:
    global _default_lock
    _default_lock = threading.Lock()  # another thread may have held it
    for g in list(_generators):
        g._after_fork()


if hasattr(os, "register_at_fork"):
    os.register_at_fork(after_in_child=_reinit_after_fork)
