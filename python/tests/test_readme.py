"""The main README's patterns and command output, checked against the real thing."""

import json
import pathlib
import re
import subprocess
import sys

import entityid

ROOT = pathlib.Path(__file__).resolve().parents[2]
README = (ROOT / "README.md").read_text(encoding="utf-8")
VECTORS = json.loads((ROOT / "spec" / "vectors.json").read_text(encoding="utf-8"))


def find(expression):
    (found,) = re.findall(expression, README, re.M)
    # In JSON Schema and OpenAPI, $ is only the very end. In Python it also matches before a line break.
    return re.compile(re.sub(r"\$$", r"\\Z", found))


USER_ID = find(r"^ +pattern: '(\^user_.+)'$")
ANY_ID = find(r"^(\^\[a-z\].+\$)$")
KEY = find(r"^regex = '''(.+)'''$")


def test_api_patterns_accept_every_normal_id_and_nothing_else():
    for v in VECTORS["valid"]:
        assert bool(ANY_ID.search(v["id"])) == (not v["secret"]), v["id"]
        assert bool(USER_ID.search(v["id"])) == (not v["secret"] and v["prefix"] == "user"), v["id"]
    assert ANY_ID.search(entityid.generate("user")) and USER_ID.search(entityid.generate("user"))


def test_api_patterns_turn_down_malformed_ids():
    # A pattern can't compare numbers or count the prefix, so these are left to maxLength and decode.
    beyond_a_pattern = {"user_AzL8n0Y58m8", "abcdefghijklmnopqrstuvwxyz0123456_00000000000"}
    for text in VECTORS["invalid"]:
        assert bool(ANY_ID.search(text)) == (text in beyond_a_pattern), text
        assert bool(USER_ID.search(text)) == (text == "user_AzL8n0Y58m8"), text


def test_key_pattern_finds_whole_keys_in_text():
    key = entityid.secret("acme_key")
    assert KEY.findall(f'TOKEN="{key}"; url=https://example.com/?k={key}&x=1') == [key, key]
    assert not KEY.search(entityid.generate("acme_key"))
    assert not KEY.search(key + "x")


def test_command_output():
    ((id, output),) = re.findall(r"^\$ python -m entityid (\S+)\n(.+?)^```", README, re.M | re.S)
    result = subprocess.run([sys.executable, "-m", "entityid", id], capture_output=True, text=True, timeout=30)
    assert result.stdout == output
