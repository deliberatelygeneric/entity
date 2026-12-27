"""Shows what is inside an ID: ``python -m entityid user_0JEZkG9znAe``."""

from __future__ import annotations

import argparse
import sys

from . import EntityError, parse


def main() -> int:
    parser = argparse.ArgumentParser(prog="entityid", description="Show an Entity ID's type and when it was made.")
    parser.add_argument("id", nargs="?", help="leave it out to type or pipe in the ID, which keeps a key out of your shell's history")
    text = parser.parse_args().id
    if text is None:
        if sys.stdin.isatty():
            print("ID: ", end="", file=sys.stderr, flush=True)
        text = sys.stdin.readline().strip()
    try:
        parsed = parse(text)
    except EntityError as error:
        print(f"entityid: {error}", file=sys.stderr)
        return 1
    print(f"type     {parsed.prefix}")
    print(f"kind     {'secret ID' if parsed.secret else 'normal ID'}")
    print(f"created  {parsed.datetime.replace(tzinfo=None).isoformat(' ', 'milliseconds')} UTC")
    print(f"number   {parsed.value}")
    print(f"node     {parsed.node}")
    print(f"counter  {parsed.sequence}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
