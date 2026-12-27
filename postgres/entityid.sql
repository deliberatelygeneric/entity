-- Entity IDs in PostgreSQL 14 or newer: https://github.com/deliberatelygeneric/entity/tree/main/postgres
--
--   entity_encode('user', 260387289985089536)  ->  'user_0JEZkG9znAe'
--   entity_decode('user_0JEZkG9znAe')          ->  260387289985089536
--   id bigint PRIMARY KEY DEFAULT entity_next_id()
--
-- Bad input is an error, and NULL stays NULL. Safe to run again.
-- SPDX-License-Identifier: Apache-2.0

CREATE OR REPLACE FUNCTION entity_encode(prefix text, value bigint) RETURNS text
LANGUAGE plpgsql IMMUTABLE STRICT PARALLEL SAFE AS $$
DECLARE
  alphabet constant text := '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz';
  rest bigint := value;
  body text := '';
BEGIN
  IF length(prefix) > 32 OR prefix COLLATE "C" !~ '^[a-z][a-z0-9]*(_[a-z0-9]+)*$' THEN
    RAISE EXCEPTION 'invalid Entity prefix' USING ERRCODE = 'invalid_parameter_value';
  END IF;
  IF value < 0 THEN
    RAISE EXCEPTION 'an Entity ID cannot hold a negative number' USING ERRCODE = 'numeric_value_out_of_range';
  END IF;
  FOR i IN 1..11 LOOP
    body := substr(alphabet, (rest % 62)::int + 1, 1) || body;
    rest := rest / 62;
  END LOOP;
  RETURN prefix || '_' || body;
END;
$$;

CREATE OR REPLACE FUNCTION entity_decode(id text) RETURNS bigint
LANGUAGE plpgsql IMMUTABLE STRICT PARALLEL SAFE AS $$
DECLARE
  alphabet constant text := '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz';
  body constant text := substring(id COLLATE "C" FROM '^[a-z][a-z0-9]*(?:_[a-z0-9]+)*_([0-9A-Za-z]{11})$');
  value bigint := 0;
BEGIN
  -- The largest body is 2^63 - 1. Byte order is number order. Errors never show the ID.
  IF body IS NULL OR length(id) > 44 OR body COLLATE "C" > 'AzL8n0Y58m7' THEN
    RAISE EXCEPTION 'not a normal Entity ID' USING ERRCODE = 'invalid_text_representation';
  END IF;
  FOR i IN 1..11 LOOP
    value := value * 62 + (strpos(alphabet COLLATE "C", substr(body, i, 1)) - 1); -- the brackets keep 2^63 - 1 from overflowing
  END LOOP;
  RETURN value;
END;
$$;

CREATE SEQUENCE IF NOT EXISTS entity_sequence;

-- A new number. Every connection takes the next value of one sequence for the 22 bits that a library fills with its
-- node and counter, so two are never the same, however many processes or servers insert at once.
CREATE OR REPLACE FUNCTION entity_next_id() RETURNS bigint
LANGUAGE sql VOLATILE PARALLEL UNSAFE
RETURN (floor(extract(epoch FROM clock_timestamp()) * 1000)::bigint - 1735689600000) << 22
  | (nextval('entity_sequence') & 4194303);
