import subprocess
import sys

NORMAL = "user_0JEZkG9znAe"
SECRET = "api_key_0JEZkG9znAgIaN1PBXkdEQE4FsRcXKZv1"


def run(*args, stdin=""):
    return subprocess.run(
        [sys.executable, "-m", "entityid", *args], input=stdin, capture_output=True, text=True, timeout=30
    )


def test_shows_the_parts_of_an_id():
    result = run(NORMAL)
    assert result.stdout.splitlines() == [
        "type     user",
        "kind     normal ID",
        "created  2026-12-20 12:46:07.694 UTC",
        "number   260387289985089536",
        "node     360",
        "counter  0",
    ]
    assert (result.returncode, result.stderr) == (0, "")


def test_never_shows_the_random_part_of_a_secret_id():
    result = run(SECRET)
    assert result.stdout.splitlines()[:2] == ["type     api_key", "kind     secret ID"]
    assert "IaN1PBXkdEQE4FsRcXKZv1" not in result.stdout


def test_reads_the_id_from_standard_input():
    # So that a key doesn't have to go into the shell's history.
    result = run(stdin=SECRET + "\n")
    assert result.stdout.startswith("type     api_key\n")
    assert result.stdout == run(SECRET).stdout


def test_a_malformed_id_is_an_error_that_does_not_repeat_it():
    for result in (run(SECRET + "x"), run(stdin=SECRET + "x"), run(stdin="")):
        assert result.returncode == 1
        assert result.stdout == ""
        assert result.stderr.startswith("entityid: ") and result.stderr.count("\n") == 1
        assert "IaN1PBXkdEQE4FsRcXKZv1" not in result.stderr


def test_help():
    result = run("--help")
    assert result.returncode == 0
    assert "usage: entityid" in result.stdout
