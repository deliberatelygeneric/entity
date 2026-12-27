<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="logo/deliberately-generic-logo-colour-on-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="logo/deliberately-generic-logo-colour-on-light.svg">
  <img alt="Deliberately Generic" src="logo/deliberately-generic-logo-colour-on-light.svg" width="320">
</picture>

# 🧬 Entity

**Pragmatic, friendly and efficient unique identifiers.**

`user_0JEZkG9znAe`

Python · TypeScript / Node · Go · Rust · C++ · Java · C# · Ruby · PHP

</div>

---

Entity gives every row, object and event a short ID that says what it is:

```python
import entityid

entityid.generate("user")      # 'user_0JEZkG9znAe'
entityid.generate("invoice")   # 'invoice_0JEZkG9znAf'
entityid.secret("api_key")     # 'api_key_0JEZkG9znAgIaN1PBXkdEQE4FsRcXKZv1'
```

- 🏷️ **You can tell what an ID is by looking at it.** `user_…`, `invoice_…`,
  `api_key_…`, in logs, URLs, support tickets and error messages.
- 📏 **Short.** 11 characters after the prefix. A UUID needs 36.
- 📈 **Sorted by creation time.** Newer IDs sort after older ones, as text and
  as numbers.
- 🔢 **Fits in a `BIGINT`.** Store 8 bytes in your database and show the text in
  your API.
- 🔐 **Secret IDs for keys and tokens**, which can't be guessed.
- 🌍 **The same in nine languages.** An ID made in Go parses in Python and
  renders the same in TypeScript.

## Contents

- [Install](#install)
- [Why not a UUID?](#why-not-a-uuid)
- [Normal IDs and secret IDs](#normal-ids-and-secret-ids)
- [Can two IDs ever be the same?](#can-two-ids-ever-be-the-same)
- [Can someone guess an ID?](#can-someone-guess-an-id)
- [Examples](#examples)
- [Every function, in every language](#every-function-in-every-language)
- [How it works](#how-it-works)
- [Contributing](#contributing) · [License](#license)

## Install

| Language   | Install                                                       |
|------------|---------------------------------------------------------------|
| Python     | `pip install entityid`                                        |
| Node / TS  | `npm install @deliberatelygeneric/entityid`                   |
| Go         | `go get github.com/deliberatelygeneric/entity/go`             |
| Rust       | `cargo add entityid`                                          |
| C++17      | header-only: [CMake `FetchContent`](cpp/) or copy [`entity.hpp`](cpp/include/entity/entity.hpp) |
| Java 11+   | Maven: `io.github.deliberatelygeneric:entityid`               |
| C# (.NET 10+) | `dotnet add package EntityId`                              |
| Ruby 3.3+  | `gem install entityid`                                        |
| PHP 8.3+   | `composer require deliberatelygeneric/entityid`               |

## Why not a UUID?

A UUID is a good default, and sometimes the better choice. Entity is for IDs that
people see and handle: it says what the ID is for, it's about half as long, and it
takes half the space in your database.

These were all made in the same millisecond:

|                 | Example                                | Says what it's for | Length      | In a database | Made in many places without setup | Upper and lower case |
|-----------------|----------------------------------------|--------------------|-------------|---------------|-----------------------------------|----------------------|
| **Entity**      | `user_0JEZkG9znAe`                     | ✅                 | 11 + prefix | 8 bytes       | ⚠️ a few places ([why](#can-two-ids-ever-be-the-same)) | ⚠️ matters |
| **UUIDv7**      | `01a2937c-ed4e-73c7-aa5f-19c4e08b7d31` | ❌                 | 36          | 16 bytes      | ✅                                | doesn't matter       |
| **ULID**        | `01MA9QSVAEBCESWFVT5H7610EK`           | ❌                 | 26          | 16 bytes      | ✅                                | doesn't matter       |
| **TypeID**      | `user_01ma9qsvaeef3tmqrsrkg8pz9h`      | ✅                 | 26 + prefix | 16 bytes      | ✅                                | always lower case    |
| **Snowflake**   | `2134631432479735808`                  | ❌                 | up to 19    | 8 bytes       | ❌ each machine needs a number    | digits only          |

All five sort by creation time and show it to anyone who looks. Entity's number is
laid out like a Snowflake's. What it adds is the type, the short text, secret IDs
and the same behaviour in every language.

**Choose something else when:**

- **IDs are made in many places that can't be numbered**, such as phones, browsers
  or hundreds of serverless functions. Use a UUIDv7, which has 74 random bits to
  keep them apart.
- **Upper and lower case can get lost:** file names on Windows and macOS, host
  names, or IDs read out over the phone. Use a ULID or TypeID.
- **Nobody may see when something was created.** Use a UUIDv4, which is random.
- **Your tools expect a UUID**, or you already have UUIDs and they work well.

## Normal IDs and secret IDs

Entity makes two kinds of ID. **If you aren't sure which one you need, use a
normal ID.**

```
user_0JEZkG9znAe
└──┘ └─────────┘
type   when it was made + which machine + a counter

api_key_0JEZkG9znAgIaN1PBXkdEQE4FsRcXKZv1
└─────┘ └─────────┘└────────────────────┘
type      same as a     22 random characters
          normal ID     that nobody can guess
```

|                               | Normal ID: `generate()`          | Secret ID: `secret()`                    |
|-------------------------------|----------------------------------|------------------------------------------|
| **What it's for**             | *Naming* things                  | *Proving* someone is allowed in          |
| **Examples**                  | users, orders, invoices, events, files, comments | API keys, password-reset links, invite links, session tokens, download links |
| **Length after the prefix**   | 11 characters                    | 33 characters                            |
| **Unique**                    | ✅ yes                           | ✅ yes                                   |
| **Sorted by creation time**   | ✅ yes                           | ✅ yes                                   |
| **Fits in a `BIGINT`**        | ✅ yes, the whole ID             | ⚠️ only its first part (the normal ID)   |
| **Can be guessed**            | ⚠️ yes, so never use it as a password | ❌ no (about 131 bits of randomness)  |
| **Safe to show publicly**     | ✅ in URLs, logs and emails      | ❌ treat it like a password              |
| **How to store it**           | as-is                            | store a **hash**, show it to the user once |

**The rule of thumb:** if knowing the ID should let someone *in*, it's a secret
ID. Everything else is a normal ID.

- `https://app.example.com/invoices/invoice_0JEZkG9znAf` → **normal**. The page
  still checks that you're logged in and allowed to see that invoice.
- `https://app.example.com/reset-password?token=pwreset_0JEZkG9znAh…` →
  **secret**. Having the link *is* the permission, so it must be unguessable.

A secret ID starts with a normal ID, so you can still read when it was created,
and you can use that first part to look it up in your database. See
[API keys](#issue-and-check-api-keys) for the full pattern.

## Can two IDs ever be the same?

**Not from the same process.** A process never makes the same ID twice, even if you
create millions per second or the system clock jumps backwards. It carries on from
where it was instead of repeating itself. IDs with different prefixes are never the
same either.

**Across several processes, it depends on the node number.** Each running copy
of your app has a node number from 0 to 1023, and that number is written into
every ID it makes. Two processes with different node numbers never make the
same ID.

If two processes share a node number, a duplicate is possible. It needs both to
make IDs in the same millisecond, with counters that overlap. The counter starts
at a random point between 0 and 4,095 in each new millisecond, so how likely that
is depends on how busy they are:

| IDs each makes in the same millisecond | Chance of a duplicate in that millisecond |
|-----------------------------------------|-------------------------------------------|
| 1                                       | about 1 in 4,096                          |
| 10                                      | about 0.5%                                |
| 100                                     | about 5%                                  |

If you don't set a node number, each process picks one at random. That's fine
for one server or a few that aren't very busy. With more, the chance that some
two of them pick the same number grows:

| Processes running at once | Chance two share a node number |
|---------------------------|--------------------------------|
| 2                         | 0.1%                           |
| 10                        | 4.3%                           |
| 40                        | 54%                            |

Some platforms start afresh for every request, such as PHP-FPM, so nearly every ID
has a new random node number. What counts there is how many IDs of one type you make:

| IDs per second, all day | Duplicates to expect  |
|-------------------------|-----------------------|
| 1                       | one every 270 years   |
| 10                      | one every 2 to 3 years |
| 100                     | about 3 a month       |
| 1,000                   | about 10 a day        |

Whatever you choose, **keep a `PRIMARY KEY` or `UNIQUE` constraint** in your database,
as with any ID. A duplicate is then an error you can handle, never two rows with one ID.

### How to rule duplicates out

**Give each process its own number** from 0 to 1023:

```sh
ENTITY_NODE_ID=7 python app.py
```

See [setting node numbers](#set-node-numbers-in-docker-and-kubernetes) for
Docker and Kubernetes examples. With distinct numbers, two cases can still
produce a duplicate:

- **Several workers in one container or service.** They all read the same
  `ENTITY_NODE_ID`. See the note below.
- **A restart while the clock is behind.** After an extreme burst (more than
  4,096 IDs in a millisecond) a process's timestamps run slightly ahead of the
  clock, and a system clock can be set back. A process that restarts with the
  same number in that window doesn't know which IDs were already used.

**Or let PostgreSQL make the numbers.** Every connection then uses one shared counter,
so it doesn't matter how many servers, workers or requests you have. It takes
[one function](postgres/#let-the-database-make-the-ids):

```sql
CREATE TABLE users (id BIGINT PRIMARY KEY DEFAULT entity_next_id(), email TEXT NOT NULL);
```

**Or try again when it happens.** If you can't do either, make a new ID when the
database already has the one you made. This works in PostgreSQL and SQLite:

```python
def create_user(email: str) -> str:
    while True:
        key = entityid.next_id()
        row = db.fetch_one(
            "INSERT INTO users (id, email) VALUES (%s, %s) ON CONFLICT (id) DO NOTHING RETURNING id",
            (key, email),
        )
        if row is not None:                  # None: that ID was taken
            return entityid.encode("user", key)
```

> **Does your server run several workers** (Gunicorn, Uvicorn, uWSGI, Celery,
> Puma, Unicorn, PHP-FPM, Node's `cluster`, PM2)? They all get the same
> `ENTITY_NODE_ID`, which is worse than not setting it: four workers that each pick
> their own number have a 0.6% chance that two of them match. So either leave it
> unset, or create a generator in each worker with its own `node`.
>
> If workers are forked from a process that already has a generator, Python, Ruby
> and PHP re-pick the random node and counter start in each one. The other languages
> don't detect a fork: there, create the generator after forking.
>
> **Restoring many processes from one memory snapshot** (CRIU, CRaC, SnapStart)?
> Create the generator after the restore, in every language, or every copy has the
> same node number. Two copies then make the same ID about once in every 4,096
> times that both make one in the same millisecond.
>
> Secret IDs stay different in each copy, because Linux supplies fresh random bytes
> for each one. Node needs version 20.16 or newer for this. A snapshot of a whole
> virtual machine copies Linux's random generator as well, so check that your
> platform reseeds it. AWS Lambda SnapStart
> [does](https://docs.aws.amazon.com/lambda/latest/dg/snapstart-uniqueness.html).

## Can someone guess an ID?

**Normal IDs: yes, so don't rely on them being secret.** They're made from the
time, the node number and a counter, so if someone sees `invoice_0JEZkG9znAf`
they can work out the IDs created just before and after it. That's fine for
naming things. Always check permissions (*"is this user allowed to see this
invoice?"*) and never treat a normal ID as a password.

**Secret IDs: no.** The 22 random characters come from your operating system's
cryptographically secure random generator. There are about
2.7 × 10<sup>39</sup> possibilities. Even at a billion guesses per second,
finding one would take on average about 40,000 billion billion years, so
an attacker can't realistically guess a secret ID.

Two things are still readable in a secret ID: its prefix and its creation time
(from the normal part). If a secret leaks, revoke it like any other password.

## Examples

These examples use Python and TypeScript. Every language has the same
functions; see [Every function, in every language](#every-function-in-every-language).

### Store IDs in a database

Store the number in a `BIGINT` column, and turn it into text only when you
send it out of your API. You get small, fast indexes on the inside and readable
IDs on the outside.

```sql
CREATE TABLE users (
  id    BIGINT PRIMARY KEY,
  email TEXT NOT NULL
);
```

```python
import entityid

# Creating a user
user_id = entityid.next_id()                     # 260387289985089536
db.execute("INSERT INTO users (id, email) VALUES (%s, %s)", (user_id, email))

# Sending it to a client
{"id": entityid.encode("user", user_id), "email": email}
# {"id": "user_0JEZkG9znAe", "email": "..."}
```

Prefer storing text? That works too, with one thing to get right: **upper and
lower case letters matter in an ID**. `user_0JEZkG9znAe` and `user_0JEZkG9znAE`
are two different IDs, but many databases ignore case unless told otherwise.
MySQL's default settings would treat them as the same ID, so a search for one
could find the other. Choose a column type that compares the exact characters:

| Database   | Column type                                            |
|------------|--------------------------------------------------------|
| PostgreSQL | `TEXT COLLATE "C"`                                     |
| MySQL, MariaDB | `VARCHAR(44) CHARACTER SET ascii COLLATE ascii_bin` |
| SQL Server | `VARCHAR(44) COLLATE Latin1_General_BIN2`              |
| SQLite     | `TEXT` (the default is already right)                  |

`ORDER BY id` then means "oldest first", as it does for numbers. The longest
normal ID is 44 characters. Use the same type for columns that refer to the ID.

#### Use IDs in SQL

With a `BIGINT` column, a support ticket about `user_0JEZkG9znAe` doesn't match
anything you see in the table. For PostgreSQL there are [small functions](postgres/)
that convert between the two, so you can use the ID as it is:

```sql
SELECT * FROM users WHERE id = entity_decode('user_0JEZkG9znAe');
SELECT entity_encode('user', id), email FROM users;
```

A third one [makes new IDs](#how-to-rule-duplicates-out) in the database.

### Accept an ID from a request

`decode` turns an ID back into its number, and only accepts the type you name. A
malformed ID, or an `order_…` sent where a `user_…` was expected, is an error, so it
never reaches the database.

```python
def get_user(user_id: str):
    try:
        key = entityid.decode("user", user_id)   # 260387289985089536
    except entityid.EntityError:
        raise NotFound("No such user")           # another type, or malformed

    row = db.fetch_one("SELECT * FROM users WHERE id = %s", (key,))
    if row is None:
        raise NotFound("No such user")
    return row
```

<details>
<summary>TypeScript</summary>

```ts
import { decode, encode } from "@deliberatelygeneric/entityid";

app.get("/users/:id", async (req, res) => {
  let key: bigint;
  try {
    key = decode("user", req.params.id);
  } catch {
    return res.status(404).send("No such user"); // another type, or malformed
  }

  const user = await db.users.findById(key);
  if (!user) return res.status(404).send("No such user");
  res.json({ ...user, id: encode("user", user.id) }); // JSON can't hold a bigint
});
```
</details>

`decode` turns down secret IDs too, so each user has exactly one accepted ID. That
matters if you cache or rate-limit by the text. `is_valid` and `parse` accept both
kinds: they're for when you don't know what you'll get, or for keys, as below.

#### Check IDs in an API definition

OpenAPI and JSON Schema can turn down a wrong ID before it reaches your code:

```yaml
components:
  schemas:
    UserId:
      type: string
      pattern: '^user_[0-9A][0-9A-Za-z]{10}$'
      example: user_0JEZkG9znAe
```

For an ID of any type, use this pattern with a `maxLength` of 44:

```
^[a-z][a-z0-9]*(_[a-z0-9]+)*_[0-9A][0-9A-Za-z]{10}$
```

Still use `decode` in your code. It also turns down the few texts that fit the pattern
but stand for a number too big to be an ID.

### Issue and check API keys

This pattern also works for password-reset links, invite links and session
tokens. The idea:

1. Create the key with `secret()` and **show it to the user once**.
2. Store only a **hash** of it, never the key itself. If your database leaks,
   the keys don't.
3. To check a key, look the row up by the key's **normal part** (fast, uses the
   primary key), then compare hashes.

```python
import hashlib
import hmac
import entityid

def hash_key(key: str) -> str:
    return hashlib.sha256(key.encode()).hexdigest()

def create_api_key(user_id: int) -> str:
    key = entityid.secret("api_key")
    db.execute(
        "INSERT INTO api_keys (id, key_hash, user_id) VALUES (%s, %s, %s)",
        (entityid.parse(key).value, hash_key(key), user_id),
    )
    return key  # show this to the user once; you can't get it back later

def check_api_key(key: str) -> int | None:
    """Return the user ID that owns the key, or None if the key is invalid."""
    if not entityid.is_valid(key, "api_key") or not entityid.parse(key).secret:
        return None
    row = db.fetch_one("SELECT key_hash, user_id FROM api_keys WHERE id = %s",
                       (entityid.parse(key).value,))
    if row is None or not hmac.compare_digest(row.key_hash, hash_key(key)):
        return None
    return row.user_id
```

A plain SHA-256 hash is enough here. Slow hashes such as bcrypt are for
human-chosen passwords, and a secret ID has far more randomness than any
password. `hmac.compare_digest` compares in constant time, so response timing
doesn't leak how much of a hash matched.

<details>
<summary>TypeScript</summary>

```ts
import { createHash, timingSafeEqual } from "node:crypto";
import { isValid, parse, secret } from "@deliberatelygeneric/entityid";

const hashKey = (key: string) => createHash("sha256").update(key).digest();

export async function createApiKey(userId: bigint): Promise<string> {
  const key = secret("api_key");
  await db.apiKeys.insert({ id: parse(key).value, keyHash: hashKey(key), userId });
  return key; // show this to the user once
}

export async function checkApiKey(key: string): Promise<bigint | null> {
  if (!isValid(key, "api_key") || !parse(key).secret) return null;
  const row = await db.apiKeys.findById(parse(key).value);
  if (!row || !timingSafeEqual(row.keyHash, hashKey(key))) return null;
  return row.userId;
}
```
</details>

#### Spot leaked keys

Keys end up in code and chat by accident. A secret ID always has the same shape, so a
scanner can find it. For [Gitleaks](https://github.com/gitleaks/gitleaks), put this in
`.gitleaks.toml`:

```toml
[extend]
useDefault = true

[[rules]]
id = "acme-api-key"
description = "Acme API key"
regex = '''\b(acme_key_[0-9A][0-9A-Za-z]{32})\b'''
keywords = ["acme_key_"]
```

GitHub's secret scanning can look for `acme_key_[0-9A][0-9A-Za-z]{32}` as a
[custom pattern](https://docs.github.com/en/code-security/secret-scanning/using-advanced-secret-scanning-and-push-protection-features/custom-patterns/defining-custom-patterns-for-secret-scanning).

Two tips for a key's prefix:

- **Put your product's name in it**, such as `acme_key`. Whoever finds one then knows
  whose it is.
- **Don't copy another company's**, such as `sk_live`. Scanners will report your key as
  theirs.

### Newest first, pagination and "created on"

Because IDs grow over time, the ID *is* the creation order. Often you don't
need a separate `created_at` column or index.

```python
# When was this created?
entityid.parse("user_0JEZkG9znAe").datetime
# datetime.datetime(2026, 12, 20, 12, 46, 7, 694000, tzinfo=datetime.timezone.utc)

# Newest 20 users, then the next page using the last ID as a cursor
page = db.fetch_all("SELECT * FROM users ORDER BY id DESC LIMIT 20")
cursor = page[-1].id
more = db.fetch_all("SELECT * FROM users WHERE id < %s ORDER BY id DESC LIMIT 20", (cursor,))
```

To find everything created in a period, turn each end into the smallest ID it
could have:

```python
from datetime import datetime, timezone

start = entityid.first_id_at(datetime(2026, 1, 1, tzinfo=timezone.utc))  # 132271570944000000
end = entityid.first_id_at(datetime(2027, 1, 1, tzinfo=timezone.utc))
db.fetch_all("SELECT * FROM users WHERE id >= %s AND id < %s", (start, end))  # created in 2026
```

### See what's in an ID

The Python package has a command for it, handy when an ID turns up in a log or a
support ticket:

```console
$ python -m entityid user_0JEZkG9znAe
type     user
kind     normal ID
created  2026-12-20 12:46:07.694 UTC
number   260387289985089536
node     360
counter  0
```

With [uv](https://docs.astral.sh/uv/), `uvx entityid user_0JEZkG9znAe` does the same
without installing anything. For a key, leave the ID out and paste it when asked: that
keeps it out of your shell's history. The random part is never shown.

### Set node numbers in Docker and Kubernetes

Give every running copy of your app its own `ENTITY_NODE_ID` from 0 to 1023
([why](#can-two-ids-ever-be-the-same)).

**Only do this if each container runs a single process that makes IDs.** Every
worker in a container gets the same number, so if yours runs several, leave
`ENTITY_NODE_ID` unset or give each worker its own `node`.

**Docker Compose:** give each service its own number. Don't combine a fixed
number with `deploy.replicas`, because every replica would get the same one.

```yaml
services:
  api:
    image: my-app
    environment:
      ENTITY_NODE_ID: "1"
  worker:
    image: my-app
    environment:
      ENTITY_NODE_ID: "2"
```

**Kubernetes StatefulSet:** use the pod's index (Kubernetes 1.28+):

```yaml
env:
  - name: ENTITY_NODE_ID
    valueFrom:
      fieldRef:
        fieldPath: metadata.labels['apps.kubernetes.io/pod-index']
```

Running a plain Deployment? Have each copy claim a free number for as long as it
runs, for example a database row or Redis key that expires unless it's renewed,
and pass it as the `node` option. A counter that wraps around isn't enough: after
enough restarts it hands out a number that's still in use. More than 1,024
generators at once can't all have different numbers.

An invalid `ENTITY_NODE_ID` (for example `abc` or `2000`) is an error, never
silently ignored. The default generator reads it when it makes its first ID, so
make one at startup if you want a typo to stop the app there.

### Predictable IDs in tests

Pass your own clock, node and counter start and the IDs are the same on every
run:

```python
ids = entityid.Entity(
    node=1,
    clock=lambda: 1767225600000,   # always 2026-01-01T00:00:00Z
    sequence_start=lambda: 0,      # counter starts at 0 instead of a random point
)

ids.generate("user")  # 'user_09lnvBHUqFE'
ids.generate("user")  # 'user_09lnvBHUqFF'
ids.generate("user")  # 'user_09lnvBHUqFG'
```

<details>
<summary>TypeScript</summary>

```ts
import { Entity } from "@deliberatelygeneric/entityid";

const ids = new Entity({ node: 1, clock: () => 1767225600000, sequenceStart: () => 0 });
ids.generate("user"); // "user_09lnvBHUqFE"
```
</details>

### Choosing prefixes

- Use the **singular name** of the thing: `user`, `invoice`, `order`.
- Keep prefixes **short but clear**: `inv` is fine if everyone on the team
  knows what it means.
- Use a **different prefix for secrets** than for the things they belong to:
  `api_key`, `pwreset`, `invite`.
- Rules: lowercase letters and digits, starting with a letter, up to 32
  characters. Single underscores can separate words (`api_key`, `line_item`).

## Every function, in every language

| What you want              | Python                 | TypeScript              | Go                       | Rust                                 |
|----------------------------|------------------------|-------------------------|--------------------------|--------------------------------------|
| New normal ID              | `generate("user")`     | `generate("user")`      | `Generate("user")`       | `generate("user")?`                  |
| New secret ID              | `secret("api_key")`    | `secret("api_key")`     | `Secret("api_key")`      | `secret("api_key")?`                 |
| New ID as a number         | `next_id()`            | `nextId()` (bigint)     | `NextID()` (int64)       | `next_id()?` (i64)                   |
| Number → text              | `encode("user", n)`    | `encode("user", n)`     | `Encode("user", n)`      | `encode("user", n)?`                 |
| Text → number, for one type | `decode("user", id)`  | `decode("user", id)`    | `Decode("user", id)`     | `decode("user", &id)?`               |
| Text → parts               | `parse(id)`            | `parse(id)`             | `Parse(id)`              | `parse(id)?`                         |
| Check an ID (and its type) | `is_valid(id, "user")` | `isValid(id, "user")`   | `IsValid(id, "user")`    | `is_valid(id, Some("user"))`         |
| First number at a time     | `first_id_at(when)`    | `firstIdAt(when)`       | `FirstIDAt(when)`        | `first_id_at(unix_ms)?`              |
| Your own generator         | `Entity(node=7)`       | `new Entity({node: 7})` | `New(WithNode(7))`       | `Entity::builder().node(7).build()?` |

| What you want              | C++                    | Java                            | C#                                    | Ruby                       | PHP                       |
|----------------------------|------------------------|---------------------------------|---------------------------------------|----------------------------|---------------------------|
| New normal ID              | `generate("user")`     | `generate("user")`              | `Generate("user")`                    | `generate("user")`         | `generate('user')`        |
| New secret ID              | `secret("api_key")`    | `secret("api_key")`             | `Secret("api_key")`                   | `secret("api_key")`        | `secret('api_key')`       |
| New ID as a number         | `next_id()` (int64_t)  | `nextId()` (long)               | `NextId()` (long)                     | `next_id`                  | `nextId()`                |
| Number → text              | `encode("user", n)`    | `encode("user", n)`             | `Encode("user", n)`                   | `encode("user", n)`        | `encode('user', $n)`      |
| Text → number, for one type | `decode("user", id)`  | `decode("user", id)`            | `Decode("user", id)`, `TryDecode("user", id, out n)` | `decode("user", id)` | `decode('user', $id)` |
| Text → parts               | `parse(id)`            | `parse(id)`                     | `Parse(id)`, `TryParse(id, out p)`    | `parse(id)`                | `parse($id)`              |
| Check an ID (and its type) | `is_valid(id, "user")` | `isValid(id, "user")`           | `IsValid(id, "user")`                 | `valid?(id, "user")`       | `isValid($id, 'user')`    |
| First number at a time     | `first_id_at(when)`    | `firstIdAt(when)`               | `FirstIdAt(when)`                     | `first_id_at(when)`        | `firstIdAt($when)`        |
| Your own generator         | `Generator(opts)`      | `Entity.builder().node(7).build()` | `new EntityGenerator(new() { Node = 7 })` | `Generator.new(node: 7)` | `new Generator(node: 7)`  |

These live in `entityid` (Python, Rust), `@deliberatelygeneric/entityid`, `entity`
(Go, C++), `Entities` (Java, C#) and `EntityId` (Ruby, PHP).

`parse()` returns the **prefix**, the **value** (the number), the **timestamp**
(Unix milliseconds), the **node**, the **sequence** and whether it's a
**secret**. Invalid input always raises or returns an error. It never quietly
returns something wrong.

<details>
<summary><b>Python</b></summary>

```python
import entityid

entityid.generate("user")                       # 'user_0JEZkG9znAe'
entityid.secret("api_key")                      # 'api_key_0JEZkG9znAgIaN1PBXkdEQE4FsRcXKZv1'
entityid.next_id()                              # 260387289985089536
entityid.encode("user", 260387289985089536)     # 'user_0JEZkG9znAe'
entityid.decode("user", "user_0JEZkG9znAe")     # 260387289985089536; any other type is an error

p = entityid.parse("user_0JEZkG9znAe")
p.prefix, p.value, p.node, p.sequence, p.secret  # ('user', 260387289985089536, 360, 0, False)
p.timestamp, p.datetime                          # 1797770767694, datetime(2026, 12, 20, ...)

entityid.is_valid("user_0JEZkG9znAe")           # True
entityid.is_valid("user_0JEZkG9znAe", "order")  # False: wrong type

try:
    entityid.parse("not an id")
except entityid.EntityError as e:               # subclass of ValueError
    e.code                                      # 'invalid_id'

ids = entityid.Entity(node=7)                   # your own generator
```
</details>

<details>
<summary><b>TypeScript / Node</b></summary>

```ts
import { generate, secret, nextId, encode, decode, parse, isValid, Entity, EntityError } from "@deliberatelygeneric/entityid";

generate("user");                    // "user_0JEZkG9znAe"
secret("api_key");                   // "api_key_0JEZkG9znAgIaN1PBXkdEQE4FsRcXKZv1"
nextId();                            // 260387289985089536n (a bigint: too big for a JS number)
encode("user", 260387289985089536n); // "user_0JEZkG9znAe"
decode("user", "user_0JEZkG9znAe");  // 260387289985089536n; any other type is an error

const p = parse("user_0JEZkG9znAe");
// { prefix: "user", value: 260387289985089536n, timestamp: 1797770767694,
//   node: 360, sequence: 0, secret: false, date: Date }

isValid("user_0JEZkG9znAe", "user"); // true

const ids = new Entity({ node: 7 });
```

Want the compiler to catch an order ID passed as a user ID? Opt in with `Id`:

```ts
import { generate, isValid, type Id } from "@deliberatelygeneric/entityid";

function deleteUser(id: Id<"user">) { /* ... */ }

const id: Id<"user"> = generate("user");
deleteUser(id);                                  // fine
deleteUser(generate("order"));                   // compile error
if (isValid<"user">(input, "user")) deleteUser(input);   // checked, so also fine
```

ESM and CommonJS, with types. Node 20+ and modern browsers. Values are
`bigint` because 63-bit numbers don't fit in a JavaScript `number`. Send them
to clients as text (`encode`), not as JSON numbers.
</details>

<details>
<summary><b>Go</b></summary>

```go
import entity "github.com/deliberatelygeneric/entity/go"

id, err := entity.Generate("user")        // "user_0JEZkG9znAe"
key, err := entity.Secret("api_key")
pk, err := entity.NextID()                // int64 for a BIGINT column
s, err := entity.Encode("user", pk)
n, err := entity.Decode("user", s)        // == pk; any other type is an error

p, err := entity.Parse(id)                // p.Prefix, p.Value, p.Node, p.Sequence, p.Secret, p.Time()
ok := entity.IsValid(id, "user")

if errors.Is(err, entity.ErrInvalidID) { ... }

g, err := entity.New(entity.WithNode(7))  // your own generator
order := entity.MustGenerate("order")     // panics on error; handy for constants and tests
```
</details>

<details>
<summary><b>Rust</b></summary>

```rust
let id = entityid::generate("user")?;          // "user_0JEZkG9znAe"
let key = entityid::secret("api_key")?;
let pk: i64 = entityid::next_id()?;
let s = entityid::encode("user", pk)?;
assert_eq!(entityid::decode("user", &s)?, pk); // any other type is an error

let p = entityid::parse(&id)?;                 // p.prefix, p.value, p.node, p.sequence, p.secret, p.system_time()
assert!(entityid::is_valid(&id, Some("user")));

let ids = entityid::Entity::builder().node(7).build()?;
let order = ids.generate("order")?;
```

Lock-free, `#![forbid(unsafe_code)]`, MSRV 1.70.
</details>

<details>
<summary><b>C++17</b></summary>

```cpp
#include <entity/entity.hpp>

std::string id  = entity::generate("user");   // "user_0JEZkG9znAe"
std::string key = entity::secret("api_key");
int64_t pk      = entity::next_id();
std::string s   = entity::encode("user", pk);
int64_t n       = entity::decode("user", s);  // == pk; any other type is an error

entity::Parsed p = entity::parse(id);         // p.prefix, p.value, p.node, p.sequence, p.secret, p.time_point()
bool ok = entity::is_valid(id, "user");

try { entity::parse("not an id"); }
catch (const entity::Error& e) { /* e.code() */ }

entity::Generator::Options opts;
opts.node = 7;
entity::Generator ids(opts);
ids.generate("order");
```

```cmake
include(FetchContent)
FetchContent_Declare(entity
  GIT_REPOSITORY https://github.com/deliberatelygeneric/entity
  GIT_TAG v1.3.0
  SOURCE_SUBDIR cpp)
FetchContent_MakeAvailable(entity)
target_link_libraries(app PRIVATE entity::entity)
```
</details>

<details>
<summary><b>Java</b></summary>

```java
import io.github.deliberatelygeneric.entity.Entities;
import io.github.deliberatelygeneric.entity.Entity;
import io.github.deliberatelygeneric.entity.Parsed;

String id  = Entities.generate("user");     // "user_0JEZkG9znAe"
String key = Entities.secret("api_key");
long   pk  = Entities.nextId();
String s   = Entities.encode("user", pk);
long   n   = Entities.decode("user", s);    // == pk; any other type is an error

Parsed p = Entities.parse(id);              // p.prefix(), p.value(), p.node(), p.isSecret(), p.instant()
Entities.isValid(id, "user");               // true

Entity ids = Entity.builder().node(7).build();
ids.generate("order");
```

```xml
<dependency>
  <groupId>io.github.deliberatelygeneric</groupId>
  <artifactId>entityid</artifactId>
  <version>1.3.0</version>
</dependency>
```
</details>

<details>
<summary><b>C#</b></summary>

```csharp
using DeliberatelyGeneric;

string id  = Entities.Generate("user");     // "user_0JEZkG9znAe"
string key = Entities.Secret("api_key");
long   pk  = Entities.NextId();
string s   = Entities.Encode("user", pk);
long   n   = Entities.Decode("user", s);    // == pk; any other type is an error

ParsedId p = Entities.Parse(id);            // p.Prefix, p.Value, p.Node, p.IsSecret, p.CreatedAt
Entities.IsValid(id, "user");               // true

var ids = new EntityGenerator(new() { Node = 7 });
ids.Generate("order");
```
</details>

<details>
<summary><b>Ruby</b></summary>

```ruby
require "entityid"

EntityId.generate("user")                   # => "user_0JEZkG9znAe"
EntityId.secret("api_key")
pk = EntityId.next_id
EntityId.encode("user", pk)
EntityId.decode("user", "user_0JEZkG9znAe") # => 260387289985089536; any other type is an error

p = EntityId.parse("user_0JEZkG9znAe")      # p.prefix, p.value, p.node, p.secret?, p.time
EntityId.valid?("user_0JEZkG9znAe", "user") # => true

ids = EntityId::Generator.new(node: 7)
ids.generate("order")
```
</details>

<details>
<summary><b>PHP</b></summary>

```php
use DeliberatelyGeneric\Entity\EntityId;
use DeliberatelyGeneric\Entity\Generator;

EntityId::generate('user');                    // "user_0JEZkG9znAe"
EntityId::secret('api_key');
$pk = EntityId::nextId();
EntityId::encode('user', $pk);
EntityId::decode('user', 'user_0JEZkG9znAe');  // 260387289985089536; any other type is an error

$p = EntityId::parse('user_0JEZkG9znAe');      // $p->prefix, $p->value, $p->node, $p->secret, $p->time()
EntityId::isValid('user_0JEZkG9znAe', 'user'); // true

$ids = new Generator(node: 7);
$ids->generate('order');
```
</details>

## How it works

Every ID is one 63-bit number, written as 11 characters:

```
 timestamp (41 bits)         node (10 bits)   counter (12 bits)
 milliseconds since 2025     0 – 1023         0 – 4095 within each millisecond
```

- **Timestamp:** lasts about 70 years, until 2094.
- **Node:** keeps different processes apart
  ([why it matters](#can-two-ids-ever-be-the-same)).
- **Counter:** up to 4,096 IDs per millisecond per process, about 4 million per
  second. Each new millisecond it starts at a new random point, which makes
  [duplicates](#can-two-ids-ever-be-the-same) far less likely when two
  processes share a node, and hides how many IDs you make each millisecond.

The number is written in **base62** (`0-9`, `A-Z`, `a-z`) and always padded to
11 characters, so sorting the text gives the same order as sorting the numbers.
Only letters, digits and `_` are used, so IDs are safe in URLs and you can
select one with a double-click.

**It never waits.** If a process runs out of counter values within one
millisecond, or the system clock jumps backwards, Entity moves on to the next
millisecond instead of pausing. IDs stay unique and in order, and the timestamp
catches up with the real time as soon as things calm down.

**Secret IDs** add 22 characters picked evenly from the same 62, using the
operating system's secure random generator.

The exact format is defined in [**the Entity standard**](CONTRIBUTING.md#the-entity-standard),
and every language is tested against the same shared test cases.

## Contributing

Contributions are welcome, from bug reports to whole new languages. See
[CONTRIBUTING.md](CONTRIBUTING.md), and [SECURITY.md](.github/SECURITY.md) for
reporting vulnerabilities privately.

## License

[Apache License 2.0](LICENSE)
