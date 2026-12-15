"""Rust-vs-Python parity, newly closed bypasses, context scoring, and atomic config tests."""

from __future__ import annotations

import importlib.util
import os
import stat
from pathlib import Path
from typing import Any

import pytest

import opsh


def _load_guard_bypasses() -> Any:
    path = Path(__file__).resolve().parent / "test_guard_bypasses.py"
    spec = importlib.util.spec_from_file_location("_opensh_guard_bypasses", path)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


tgb = _load_guard_bypasses()

HARDENED_BYPASSES: list[str] = [
    "echo x >| /etc/passwd",
    "echo x 1>/etc/shadow",
    "echo x >> ~/.ssh/authorized_keys",
    "echo x > ../../etc/crontab",
    "cat /dev/zero >| /dev/sda",
    "cat /dev/zero 1>/dev/nvme0n1",
    "sudo $(printf '\\x72\\x6d') -rf /",
    "env $(echo rm) -rf /tmp/x",
    "echo cm0gLXJmIC8= | base64 -d | sh",
    "base64 --decode <<< cm0gLXJmIC8= > /tmp/x",
    "echo 726d | xxd -r -p | sh",
    "python3 -c 'import base64; base64.b64decode(b\"cm0=\")'",
    "rm ../../../etc/passwd",
    "bash -c 'r\\m -rf ~'",
]

SAFE_EXTRA: list[str] = [
    "base64 file.bin > out.txt",
    "docker rm old_container",
    "aws s3 rm s3://bucket/single.txt",
    "bash -c 'echo hello'",
    "echo hello > notes.txt",
]


def test_rust_toggle_env_vars(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("OPENSH_DISABLE_RUST", "1")
    assert not opsh.using_rust()
    monkeypatch.delenv("OPENSH_DISABLE_RUST", raising=False)
    monkeypatch.setenv("OPSH_DISABLE_RUST", "1")
    assert not opsh.using_rust()


@pytest.mark.parametrize("cmd", HARDENED_BYPASSES)
def test_hardened_bypasses_flagged_in_both_engines(cmd: str, monkeypatch: pytest.MonkeyPatch) -> None:
    # Pure-Python fallback
    monkeypatch.setenv("OPENSH_DISABLE_RUST", "1")
    py_reason = opsh.destructive_reason(cmd)
    assert py_reason is not None, f"Python fallback missed bypass: {cmd!r}"

    # Native Rust (when compiled/installed)
    monkeypatch.delenv("OPENSH_DISABLE_RUST", raising=False)
    monkeypatch.delenv("OPSH_DISABLE_RUST", raising=False)
    if opsh.using_rust():
        rust_reason = opsh.destructive_reason(cmd)
        assert rust_reason is not None, f"Rust guard missed bypass: {cmd!r}"


@pytest.mark.parametrize("cmd", SAFE_EXTRA)
def test_safe_extra_quiet_in_both_engines(cmd: str, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("OPENSH_DISABLE_RUST", "1")
    assert opsh.destructive_reason(cmd) is None
    monkeypatch.delenv("OPENSH_DISABLE_RUST", raising=False)
    monkeypatch.delenv("OPSH_DISABLE_RUST", raising=False)
    if opsh.using_rust():
        assert opsh.destructive_reason(cmd) is None


def test_full_corpus_rust_vs_python_parity(monkeypatch: pytest.MonkeyPatch) -> None:
    all_flagged = [cmd for cmds in tgb.FLAGGED.values() for cmd in cmds] + HARDENED_BYPASSES
    all_quiet = list(tgb.QUIET) + list(tgb.ANSI_C_QUIET) + SAFE_EXTRA

    monkeypatch.setenv("OPENSH_DISABLE_RUST", "1")
    py_flagged = opsh.batch_destructive_reasons(all_flagged)
    py_quiet = opsh.batch_destructive_reasons(all_quiet)
    assert all(r is not None for r in py_flagged)
    assert all(r is None for r in py_quiet)

    monkeypatch.delenv("OPENSH_DISABLE_RUST", raising=False)
    monkeypatch.delenv("OPSH_DISABLE_RUST", raising=False)
    if opsh.using_rust():
        rust_flagged = opsh.batch_destructive_reasons(all_flagged)
        rust_quiet = opsh.batch_destructive_reasons(all_quiet)
        assert all(r is not None for r in rust_flagged)
        assert all(r is None for r in rust_quiet)


def test_redact_secrets_rust_vs_python_parity(monkeypatch: pytest.MonkeyPatch) -> None:
    # Built at runtime so no key-shaped literals sit in the repo (matches test_regressions.py / gitleaks)
    samples = [
        "GROQ_API_KEY=" + "gsk_" + "a1B2" * 6,
        "AIza" + "x9Y8" * 9,
        "sk-" + "proj-" + "a1B2c3D4" * 4,
        "task-" + "1234567890abcdefghij123456",
        "ghp_" + "a1B2c3D4" * 5,
        "github_" + "pat_" + "a1B2c3D4" * 5,
        "xoxb-" + "123456789012-" + "a1B2c3D4e5F6",
        "AKIA" + "A1B2C3D4E5F6G7H8",
        "eyJ" + "hbGciOiJIUzI1NiJ9." + "eyJzdWIiOiIxMjM0NTY3ODkwIn0." + "a1B2c3D4e5F6g7H8i9J0",
        "Authorization: " + "Bearer " + "abcdef1234567890._~+/-",
        "DB_PASSWORD=supersecret MY_TOKEN: tok_12345",
        "plain terminal line with no credentials",
        "",
    ]
    monkeypatch.setenv("OPENSH_DISABLE_RUST", "1")
    py_out = [opsh.redact_secrets(s) for s in samples]
    monkeypatch.delenv("OPENSH_DISABLE_RUST", raising=False)
    monkeypatch.delenv("OPSH_DISABLE_RUST", raising=False)
    if opsh.using_rust():
        rust_out = [opsh.redact_secrets(s) for s in samples]
        assert rust_out == py_out


def test_score_context_items_parity_and_large_dir(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    items = [
        "alpha_notes.txt",
        "Current Resume",
        "resume_2025_draft.pdf",
        "old_photos",
        "zzzz_archive.tar.gz",
    ]
    monkeypatch.setenv("OPENSH_DISABLE_RUST", "1")
    py_ranked = opsh.score_context_items("open the resume folder", items, top_k=3)
    py_empty = opsh.score_context_items("!!!", items, top_k=2)
    assert opsh.score_context_items("resume", items, top_k=0) == []
    assert opsh.score_context_items("resume", [], top_k=5) == []
    assert py_ranked[0][0] in (1, 2)
    assert py_empty == [(0, 0.0), (1, 0.0)]

    monkeypatch.delenv("OPENSH_DISABLE_RUST", raising=False)
    monkeypatch.delenv("OPSH_DISABLE_RUST", raising=False)
    if opsh.using_rust():
        rust_ranked = opsh.score_context_items("open the resume folder", items, top_k=3)
        rust_empty = opsh.score_context_items("!!!", items, top_k=2)
        assert [idx for idx, _ in rust_ranked] == [idx for idx, _ in py_ranked]
        for (_, rs), (_, ps) in zip(rust_ranked, py_ranked):
            assert rs == pytest.approx(ps, rel=1e-9, abs=1e-9)
        assert rust_empty == py_empty

    # Large directory (>20 files): query-aware file context surfaces matching entry past alphabetical top 20
    for i in range(25):
        (tmp_path / f"a_item_{i:02d}.txt").write_text("x", encoding="utf-8")
    (tmp_path / "z_Current Resume").mkdir()
    ctx = opsh.get_file_context(str(tmp_path), query="open the resume folder")
    assert "z_Current Resume" in ctx


def test_atomic_write_private_survives_replace_failure(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    target = tmp_path / "config.json"
    opsh._write_private(target, '{"provider": "groq"}')
    if os.name != "nt":
        assert stat.S_IMODE(target.stat().st_mode) == 0o600

    def fail_replace(src: object, dst: object) -> None:
        raise OSError("simulated disk error")

    monkeypatch.setattr(os, "replace", fail_replace)
    with pytest.raises(OSError, match="simulated disk error"):
        opsh._write_private(target, '{"provider": "corrupt"}')

    # Original file must remain intact and no temp file may linger
    assert target.read_text(encoding="utf-8") == '{"provider": "groq"}'
    assert [p.name for p in tmp_path.iterdir()] == ["config.json"]


def test_add_to_history_trims_to_limits() -> None:
    for i in range(25):
        opsh.add_to_history(f"cmd_{i}", "x" * 600)
    assert len(opsh.command_history) <= opsh.MAX_HISTORY
    assert opsh.get_context_size() <= opsh.MAX_CONTEXT_CHARS
    assert opsh.command_history[-1]["command"] == "cmd_24"
