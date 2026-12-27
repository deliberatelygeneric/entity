# entityid (Python)

The Python implementation of Entity: pragmatic, friendly and efficient unique IDs such as `user_0JEZkG9znAe`.
See the [main README](https://github.com/deliberatelygeneric/entity#readme) for the format and the other languages.

```sh
pip install entityid
```

```python
import entityid
from datetime import datetime, timezone

user_id = entityid.generate("user")      # "user_0JEZkG9znAe"
key = entityid.secret("api_key")         # "api_key_0JEZkG9znAe" + 22 random characters
pk = entityid.next_id()                  # raw integer for a BIGINT primary key
entityid.encode("user", pk)              # render a stored integer
entityid.decode("user", user_id)         # and back: any other type, or a secret ID, is an error

p = entityid.parse(user_id)              # prefix, value, timestamp, node, sequence, secret, datetime
entityid.is_valid(user_id, "user")       # True

# Rows created since 2026 began: WHERE id >= start
start = entityid.first_id_at(datetime(2026, 1, 1, tzinfo=timezone.utc))
```

These share a default generator, created on first use. To choose a node or a test clock, create your own and share it:

```python
ids = entityid.Entity(node=7)

# The same IDs on every run, for tests
ids = entityid.Entity(node=1, clock=lambda: 1767225600000, sequence_start=lambda: 0)
ids.generate("user")                     # "user_09lnvBHUqFE"
```

- The node comes from `node=`, else `ENTITY_NODE_ID`, else a random value. An invalid `ENTITY_NODE_ID` is an error on
  first use.
- Generators in one process that share a node share a counter too, so they never repeat each other's IDs, unless one has
  its own `clock` or `sequence_start`.
- **Servers with several workers** (Gunicorn, Uvicorn, uWSGI, Celery): each worker picks its own random node, also after
  a fork. A node set explicitly or through `ENTITY_NODE_ID` is shared by every worker, so leave it unset or create a
  generator per worker. See
  [Can two IDs ever be the same?](https://github.com/deliberatelygeneric/entity#can-two-ids-ever-be-the-same)
- Failures raise `EntityError` (a `ValueError`) with a `code` such as `"invalid_id"`. Messages never contain the ID
  being parsed.
- For an ID you were sent, use `decode`. `is_valid` accepts normal and secret IDs: check `.secret` where only one kind is
  allowed.
- `python -m entityid user_0JEZkG9znAe`, or `uvx entityid user_0JEZkG9znAe`, shows an ID's type and creation time.
- Thread-safe, fully typed, no dependencies. Needs Python 3.10 or newer.

Licensed under Apache-2.0.
