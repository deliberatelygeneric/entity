#!/usr/bin/env python3
"""Check or bump the version shared by every Entity package.

    python3 scripts/version.py              # print the version; fail if packages disagree
    python3 scripts/version.py bump 1.2.0   # set every package to 1.2.0 and date the changelog

Pushing a version bump to main publishes everything (see .github/workflows/release.yml).
"""

from __future__ import annotations

import datetime
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SEMVER = r"(\d+)\.(\d+)\.(\d+)"

# (file, regex with one group around the version) for every single-value location.
LOCATIONS = [
    ("python/pyproject.toml", r'^version = "([^"]+)"'),
    ("python/src/entityid/__init__.py", r'^__version__ = "([^"]+)"'),
    ("node/src/index.ts", r'^export const VERSION = "([^"]+)";'),
    ("go/entity.go", r'^const Version = "([^"]+)"'),
    ("rust/Cargo.toml", r'^version = "([^"]+)"'),
    ("cpp/CMakeLists.txt", r"^\s+VERSION (\S+)"),
    ("java/pom.xml", r"^  <version>([^<]+)</version>"),
    ("csharp/src/EntityId/EntityId.csproj", r"^\s+<Version>([^<]+)</Version>"),
    ("ruby/lib/entityid/version.rb", r'^  VERSION = "([^"]+)"'),
    ("cpp/include/entity/entity.hpp", r'^#define ENTITY_VERSION_STRING "([^"]+)"'),
]
CPP_HEADER = "cpp/include/entity/entity.hpp"
NODE_JSON = ["node/package.json", "node/package-lock.json"]
# Docs that show the current version to users; updated on bump, not checked.
DOCS = [
    ("README.md", r"(<version>)[^<]+(</version>)"),
    ("README.md", r"(GIT_TAG v)[0-9.]+()"),
    ("cpp/README.md", r"(GIT_TAG        v)[0-9.]+()"),
    ("java/README.md", r"(<version>)[^<]+(</version>)"),
    ("csharp/README.md", r"(--branch v)[0-9.]+()"),
    ("ruby/README.md", r"(--branch v)[0-9.]+()"),
    ("ruby/README.md", r'(tag: "v)[0-9.]+()'),
]


def read(path: str) -> str:
    return (ROOT / path).read_text(encoding="utf-8")


def write(path: str, text: str) -> None:
    (ROOT / path).write_text(text, encoding="utf-8")


def current_versions() -> dict[str, str]:
    found = {}
    for path, pattern in LOCATIONS:
        m = re.search(pattern, read(path), re.M)
        if not m:
            raise SystemExit(f"{path}: version not found")
        found[path] = m.group(1)
    header = read(CPP_HEADER)
    parts = [re.search(rf"#define ENTITY_VERSION_{p} (\d+)", header) for p in ("MAJOR", "MINOR", "PATCH")]
    if not all(parts):
        raise SystemExit(f"{CPP_HEADER}: version macros not found")
    found[CPP_HEADER + " (numbers)"] = ".".join(m.group(1) for m in parts)
    pkg = json.loads(read(NODE_JSON[0]))
    lock = json.loads(read(NODE_JSON[1]))
    found[NODE_JSON[0]] = pkg["version"]
    found[NODE_JSON[1]] = lock["version"]
    found[NODE_JSON[1] + " (packages)"] = lock["packages"][""]["version"]
    return found


def check() -> str:
    found = current_versions()
    versions = set(found.values())
    if len(versions) != 1:
        width = max(map(len, found))
        lines = "\n".join(f"  {k:<{width}}  {v}" for k, v in found.items())
        raise SystemExit(f"Package versions disagree:\n{lines}")
    return versions.pop()


def bump(new: str) -> None:
    if not re.fullmatch(SEMVER, new):
        raise SystemExit(f"not a MAJOR.MINOR.PATCH version: {new!r}")
    old = check()
    if tuple(map(int, new.split("."))) <= tuple(map(int, old.split("."))):
        raise SystemExit(f"{new} is not greater than the current version {old}")
    major = int(new.split(".")[0])
    if major >= 2 and f"/entity/go/v{major}\n" not in read("go/go.mod"):
        # Go refuses v2+ tags otherwise, and a pushed tag can't be taken back.
        raise SystemExit(f"first change the module path in go/go.mod, and every import of it, to end in /v{major}")

    for path, pattern in LOCATIONS:
        text = read(path)
        m = re.search(pattern, text, re.M)
        write(path, text[: m.start(1)] + new + text[m.end(1) :])

    major, minor, patch = new.split(".")
    header = read(CPP_HEADER)
    for name, value in (("MAJOR", major), ("MINOR", minor), ("PATCH", patch)):
        header = re.sub(rf"(#define ENTITY_VERSION_{name} )\d+", rf"\g<1>{value}", header)
    write(CPP_HEADER, header)

    for path in NODE_JSON:
        data = json.loads(read(path))
        data["version"] = new
        if "packages" in data:
            data["packages"][""]["version"] = new
        write(path, json.dumps(data, indent=2, ensure_ascii=False) + "\n")

    for path, pattern in DOCS:
        write(path, re.sub(pattern, rf"\g<1>{new}\g<2>", read(path)))

    changelog = read("CHANGELOG.md")
    today = datetime.date.today().isoformat()
    if f"## [{new}]" not in changelog:
        changelog = changelog.replace("## [Unreleased]\n", f"## [Unreleased]\n\n## [{new}] - {today}\n", 1)
        changelog = re.sub(
            r"^\[Unreleased\]: (.*)/compare/v[0-9.]+\.\.\.HEAD$",
            rf"[Unreleased]: \1/compare/v{new}...HEAD\n[{new}]: \1/compare/v{old}...v{new}",
            changelog,
            count=1,
            flags=re.M,
        )
        write("CHANGELOG.md", changelog)

    assert check() == new
    print(f"{old} -> {new}")
    print(f'Next: review CHANGELOG.md, then  git commit -am "chore(release): {new}" && git push')


def main(argv: list[str]) -> None:
    if not argv:
        print(check())
    elif argv[0] == "bump" and len(argv) == 2:
        bump(argv[1])
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
