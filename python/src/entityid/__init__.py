"""🧬 Entity — pragmatic, friendly and efficient unique identifiers.

>>> import entityid
>>> entityid.generate("user")          # doctest: +SKIP
'user_0JEZkG9znAe'
"""

from __future__ import annotations

import math
import os
import re
import secrets as _secrets
import threading
import time
import weakref
from dataclasses import dataclass
from datetime import datetime, timedelta, timezone
from typing import Callable, Dict, NoReturn, Optional, Tuple, Union

__all__ = [
    "ALPHABET",
    "DEFAULT_EPOCH",
    "Entity",
    "EntityError",
    "Parsed",
    "decode",
    "encode",
    "first_id_at",
    "generate",
    "is_valid",
    "next_id",
    "parse",
    "secret",
]

__version__ = "1.2.1"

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
_ID_RE = re.compile(rf"({_PREFIX_RE.pattern})_([0-9A-Za-z]{{{BODY_LENGTH}}})([0-9A-Za-z]{{{SECRET_LENGTH}}})?")
MAX_ID_LENGTH = MAX_PREFIX_LENGTH + 1 + BODY_LENGTH + SECRET_LENGTH
_MAX_BODY = "AzL8n0Y58m7"  # MAX_VALUE in base62; string order is numeric order
_INDEX = {c: i for i, c in enumerate(ALPHABET)}
_PAIRS = [a + b for a in ALPHABET for b in ALPHABET]  # two digits at a time: 62 * 62 = 3844
_PAIR_INDEX = {pair: i for i, pair in enumerate(_PAIRS)}
_D4 = 62**4
_D8 = 62**8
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


@dataclass(frozen=True, init=False)
class Parsed:
    """The decoded parts of an Entity ID."""

    prefix: str
    value: int
    timestamp: int  # Unix milliseconds
    node: int
    sequence: int
    secret: bool

    # The generated __init__ of a frozen dataclass is about twice as slow.
    def __init__(self, prefix: str, value: int, timestamp: int, node: int, sequence: int, secret: bool) -> None:
        fields = self.__dict__
        fields["prefix"] = prefix
        fields["value"] = value
        fields["timestamp"] = timestamp
        fields["node"] = node
        fields["sequence"] = sequence
        fields["secret"] = secret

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


_last_prefix: Optional[str] = None  # the last prefix that passed, so repeats skip the regex


def _check_prefix(prefix: str) -> None:
    global _last_prefix
    if prefix is _last_prefix and prefix is not None:
        return
    if not _valid_prefix(prefix):
        raise EntityError(f"invalid prefix: {prefix!r}", "invalid_prefix")
    _last_prefix = prefix


def _encode62(value: int) -> str:
    high, low = divmod(value, _D8)
    mid, low = divmod(low, _D4)
    pairs = _PAIRS
    return (
        f"{ALPHABET[high // 3844]}{pairs[high % 3844]}"
        f"{pairs[mid // 3844]}{pairs[mid % 3844]}{pairs[low // 3844]}{pairs[low % 3844]}"
    )


def _show(value: object) -> str:
    try:
        return repr(value)
    except ValueError:  # Python won't print integers above 4,300 digits
        return "a huge integer"


def _decode62(body: str) -> int:
    pairs = _PAIR_INDEX
    return (
        (_INDEX[body[0]] * 3844 + pairs[body[1:3]]) * _D8
        + (pairs[body[3:5]] * 3844 + pairs[body[5:7]]) * _D4
        + pairs[body[7:9]] * 3844
        + pairs[body[9:11]]
    )


def _random62(length: int) -> str:
    out = os.urandom(length + 10).translate(_BYTE_CHARS, _REJECTED_BYTES)
    while len(out) < length:
        out += os.urandom(length + 10).translate(_BYTE_CHARS, _REJECTED_BYTES)
    return out[:length].decode("ascii")


def encode(prefix: str, value: int) -> str:
    """Render a stored 63-bit integer as an Entity ID string."""
    _check_prefix(prefix)
    if isinstance(value, bool) or not isinstance(value, int) or not 0 <= value <= MAX_VALUE:
        raise EntityError(f"value out of range: {_show(value)}", "invalid_value")
    return f"{prefix}_{_encode62(value)}"


def _match(id: str) -> Optional["re.Match[str]"]:
    """Match an ID into prefix, body and secret, or return None if it is malformed."""
    if not isinstance(id, str) or len(id) > MAX_ID_LENGTH:
        return None
    match = _ID_RE.fullmatch(id)
    if match is None or match.end(1) > MAX_PREFIX_LENGTH or match[2] > _MAX_BODY:
        return None
    return match


def _explain(id: str) -> EntityError:
    """Say why :func:`_match` turned an ID down."""
    if not isinstance(id, str):
        return EntityError("ID must be a string")
    prefix, sep, body = id.rpartition("_")
    if not sep:
        return EntityError("missing prefix separator in ID")
    if not _valid_prefix(prefix):
        # Not echoed: with stray text after a secret ID, this holds the secret.
        return EntityError("invalid prefix in ID")
    if _ID_RE.fullmatch(id) is None:
        return EntityError("invalid length or character in ID")
    return EntityError("ID value overflows 63 bits")


def decode(prefix: str, id: str) -> int:
    """Return the integer inside an ID of the type ``prefix``: the inverse of :func:`encode`.

    Use it for an ID you were sent. Another type, a malformed ID and a secret
    ID are all errors with the code ``invalid_id``, so each integer has exactly
    one accepted text.
    """
    if not _valid_prefix(prefix):
        # Not echoed: with the arguments swapped, this is the ID.
        raise EntityError("invalid prefix, expected decode(prefix, id)", "invalid_prefix")
    match = _match(id)
    if match is None:
        raise _explain(id)
    if match[1] != prefix:
        raise EntityError("ID has a different prefix")
    if match[3] is not None:
        raise EntityError("expected a normal ID, got a secret ID")
    return _decode62(match[2])


def _parse(id: str, epoch: int) -> Parsed:
    match = _match(id)
    if match is None:
        raise _explain(id)
    prefix, body, secret_part = match.groups()
    value = _decode62(body)
    return Parsed(
        prefix,
        value,
        (value >> 22) + epoch,
        (value >> 12) & MAX_NODE,
        value & MAX_SEQUENCE,
        secret_part is not None,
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
    match = _match(id)
    return match is not None and (prefix is None or match[1] == prefix)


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


def _random_start() -> int:
    # Read from the OS each time. Processes restored from one memory snapshot
    # would all repeat the output of a generator kept in memory.
    return int.from_bytes(os.urandom(2), "big")


class _Counter:
    """The last timestamp and sequence issued for one node."""

    __slots__ = ("lock", "last", "sequence")

    def __init__(self) -> None:
        self.lock = threading.Lock()
        self.last = -1
        self.sequence = 0


# Generators in one process that share a node share its counter as well, so
# they never repeat each other's IDs. Kept for good: a generator created later
# must carry on from here.
_counters: Dict[Tuple[int, int], _Counter] = {}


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
        new millisecond (only the low 12 bits are used). Defaults to random
        bytes from the OS. Mainly useful in tests.

    Generators in one process with the same node and epoch share a counter, so
    they never repeat each other's IDs. One with its own ``clock`` or
    ``sequence_start`` doesn't.
    """

    __slots__ = (
        "node",
        "epoch",
        "_clock",
        "_start",
        "_counter",
        "_shared",
        "_random_node",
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
        if clock is not None and not callable(clock):
            raise EntityError(f"clock must be callable, got {_show(clock)}", "invalid_value")
        if sequence_start is not None and not callable(sequence_start):
            raise EntityError(f"sequence_start must be callable, got {_show(sequence_start)}", "invalid_value")
        self.node = node
        self.epoch = epoch
        self._clock = _system_clock if clock is None else _whole_milliseconds(clock)
        self._start = sequence_start or _random_start
        self._shared = clock is None and sequence_start is None
        self._counter = self._new_counter()
        _generators.add(self)

    def __reduce__(self) -> NoReturn:  # used by copy, deepcopy and pickle
        raise TypeError("a generator can't be copied: the copy would repeat its IDs")

    def _new_counter(self) -> _Counter:
        return _counters.setdefault((self.node, self.epoch), _Counter()) if self._shared else _Counter()

    def _after_fork(self) -> None:
        # A forked child inherits its parent's random node, so without this
        # every pre-forked worker would use the same one.
        self._counter.lock = threading.Lock()  # another thread may have held it
        if self._random_node:
            self.node = _secrets.randbelow(MAX_NODE + 1)
            self._counter = self._new_counter()

    def next_id(self) -> int:
        """Return the next raw 63-bit integer (ideal for a BIGINT primary key)."""
        counter = self._counter
        with counter.lock:
            now = self._clock() - self.epoch
            if now < 0:
                raise EntityError("clock is before the epoch", "clock_before_epoch")
            if now > counter.last:
                start = self._start()
                if not isinstance(start, int):
                    raise EntityError(f"sequence_start returned {_show(start)}, not an integer", "invalid_value")
                counter.last = now
                counter.sequence = start & MAX_SEQUENCE
            else:
                counter.sequence += 1
                if counter.sequence > MAX_SEQUENCE:
                    counter.last += 1
                    counter.sequence = 0
            if counter.last > MAX_TIMESTAMP:
                raise EntityError("timestamp space exhausted for this epoch", "exhausted")
            return (counter.last << 22) | (self.node << 12) | counter.sequence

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
    return (_default or _gen()).generate(prefix)


def secret(prefix: str) -> str:
    """Return a new secret ID from the default generator."""
    return (_default or _gen()).secret(prefix)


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
    for counter in _counters.values():
        counter.lock = threading.Lock()
    for g in list(_generators):
        g._after_fork()


if hasattr(os, "register_at_fork"):
    os.register_at_fork(after_in_child=_reinit_after_fork)
