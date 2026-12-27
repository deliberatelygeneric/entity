# Entity IDs in PostgreSQL

Two functions for a `BIGINT` column that holds Entity numbers, so you can use the text form in a query.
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
- To create IDs, use one of the [libraries](https://github.com/deliberatelygeneric/entity#install). These functions
  only convert them.

## Development

`npm ci && npm test` runs the shared test vectors in a PostgreSQL that runs inside Node.

Licensed under Apache-2.0.
