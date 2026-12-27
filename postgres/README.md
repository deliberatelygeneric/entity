# Entity IDs in PostgreSQL

Functions for a `BIGINT` column that holds Entity numbers: two convert to and from the text form, so you can use it in a
query, and one makes new IDs.
See the [main README](https://github.com/deliberatelygeneric/entity#readme) for what Entity is.

## Install

Run [`entityid.sql`](entityid.sql) once in your database, by hand or as a migration:

```sh
curl -fsSLO https://raw.githubusercontent.com/deliberatelygeneric/entity/main/postgres/entityid.sql
psql "$DATABASE_URL" -f entityid.sql
```

It works on PostgreSQL 14 and newer, needs no extension, and is safe to run again.

## Usage

```sql
-- Someone sends you an ID
SELECT * FROM users WHERE id = entity_decode('user_0JEZkG9znAe');

-- Show IDs the way your API does
SELECT entity_encode('user', id) AS id, email FROM users;

-- Or make that permanent
CREATE VIEW users_readable AS
  SELECT entity_encode('user', id) AS user_id, email FROM users;
```

- `entity_decode` returns the number for an ID of any type, so check that the prefix belongs to the table you're
  querying. The number it returns is looked up with the primary key's index as usual.
- A malformed ID, an invalid prefix or a negative number is an error. `NULL` stays `NULL`.
- Secret IDs are an error too. Don't put API keys in queries: PostgreSQL can write the query to its log.

## Let the database make the IDs

```sql
CREATE TABLE users (
  id    BIGINT PRIMARY KEY DEFAULT entity_next_id(),
  email TEXT NOT NULL
);

INSERT INTO users (email) VALUES ('sam@example.com') RETURNING entity_encode('user', id);
```

Two IDs are then never the same, however many servers, workers or requests insert at once: every connection takes the
next value of one sequence, `entity_sequence`. That suits PHP-FPM and serverless functions, where giving each process its
own node number isn't practical.

- **Make every ID in the table this way.** One made by a library in the same millisecond could match.
- A role that inserts rows needs the sequence: `GRANT USAGE ON SEQUENCE entity_sequence TO your_app;`
- They sort by creation time and work with every library. The `node` and `sequence` that `parse` shows are parts of the
  sequence's value, so they don't say where an ID was made.
- It can't make secret IDs. Use one of the [libraries](https://github.com/deliberatelygeneric/entity#install) for those.

## Development

`npm ci && npm test` runs the shared test vectors in a PostgreSQL that runs inside Node.

Licensed under Apache-2.0.
