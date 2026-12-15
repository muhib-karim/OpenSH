#!/usr/bin/env python3
"""Reproducible BEFORE vs AFTER benchmark for OpenSH Ponytail optimizations and opensh_fast (Rust)."""

from __future__ import annotations

import importlib.util
import os
import platform
import re
import statistics
import sys
import time
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

import opsh  # noqa: E402


def _load_guard_bypasses() -> Any:
    path = ROOT / "tests" / "test_guard_bypasses.py"
    spec = importlib.util.spec_from_file_location("_opensh_guard_bypasses", path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"Could not load {path}")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


tgb = _load_guard_bypasses()


# --- Exact pre-optimization baseline implementations (for honest BEFORE comparison) ---
def _baseline_guard_views(cmd: str) -> list[str]:
    raw = cmd.translate(opsh._DASHES).translate(opsh._QUOTES)
    raw = re.sub(r"\\\r?\n", "", raw)
    text = re.sub(r"/\*.*?\*/", " ", raw, flags=re.DOTALL)
    text = re.sub(r"\$\{?IFS\}?", " ", text)
    text = re.sub(r"\$\{\w*\}", "", text)
    text = re.sub(r"\$(?=['\"])", "", text)
    text = re.sub(r"[\"'`^]", "", text)
    text = re.sub(r"\\(?=[A-Za-z-])", "", text)
    return [raw, re.sub(r"[ \t]+", " ", text)]


def _baseline_destructive_reason(cmd: str) -> str | None:
    if not cmd:
        return None
    for view in _baseline_guard_views(cmd):
        for reason, pattern in opsh._GUARD:
            if pattern.search(view):
                return reason
    return None


def _baseline_is_natural_language(text: str) -> bool:
    if text.startswith("!") or text.lower() in opsh.EXIT_WORDS:
        return False
    if opsh._reads_like_prose(text):
        return True
    shell_commands = list(opsh._UNIX_SHELL_COMMANDS)
    shell_starters = list(opsh._UNIX_SHELL_STARTERS)
    text_lower = text.lower()
    if text_lower in [c.lower() for c in shell_commands]:
        return False
    return not any(text.lower().startswith(s.lower()) for s in shell_starters)


def median_ms(fn: object, rounds: int = 9, warmup: int = 2) -> float:
    callable_fn = fn  # type: ignore[assignment]
    for _ in range(warmup):
        callable_fn()
    samples: list[float] = []
    for _ in range(rounds):
        t0 = time.perf_counter()
        callable_fn()
        samples.append((time.perf_counter() - t0) * 1000.0)
    return statistics.median(samples)


def main() -> None:
    flagged = [c for cmds in tgb.FLAGGED.values() for c in cmds]
    quiet = list(tgb.QUIET) + list(tgb.ANSI_C_QUIET)
    # Realistic 2,000-command workload: ~80% everyday safe commands, ~20% destructive/obfuscated
    commands = (quiet * 15 + flagged)[:2000]

    # 1,000 multi-line terminal output chunks with mixed secrets + normal text
    groq_pfx = "gsk" + "_"
    bearer_pfx = "Bearer" + " "
    secret_chunks = [
        f"line {i}: GROQ_API_KEY={groq_pfx}a1B2c3D4e5F6g7H8i9J0{i:04d} "
        f"Authorization: {bearer_pfx}tok_{i:04d}abcdefghij1234 "
        f"normal log output for build step {i}\n"
        f"status=ok elapsed={i}ms path=/var/log/app_{i}.log"
        for i in range(1000)
    ]

    # 2,000 directory/history entries ranked against 50 natural-language queries
    ctx_items = [
        f"project_{i // 50}_module_{i % 50}_resume_notes_{i}.txt"
        if i % 37 == 0
        else f"src/service_{i // 20}/handler_{i:04d}.py"
        for i in range(2000)
    ]
    queries = [
        "open the resume notes folder",
        "find handler 0420 in service 21",
        "show project 12 module 3",
        "check recent python service files",
        "locate deployment script",
    ] * 10

    # 20,000 classifier inputs (mix of shell commands & English requests)
    nl_inputs = (
        [
            "ls -la",
            "git status",
            "docker ps -a",
            "find all pdf files modified this week",
            "compress the logs folder into a zip",
            "open the resume folder",
            "python3 -m pytest -q",
            "cat README.md",
            "show disk usage sorted by size",
            "export PATH=/usr/local/bin:$PATH",
        ]
        * 2000
    )

    # Benchmark 1: Safety guard (2,000 mixed commands)
    os.environ["OPENSH_DISABLE_RUST"] = "1"
    t_guard_base = median_ms(lambda: [_baseline_destructive_reason(c) for c in commands])
    t_guard_py = median_ms(lambda: [opsh.destructive_reason(c) for c in commands])

    os.environ.pop("OPENSH_DISABLE_RUST", None)
    os.environ.pop("OPSH_DISABLE_RUST", None)
    has_rust = opsh.using_rust()
    t_guard_rust_single = median_ms(lambda: [opsh.destructive_reason(c) for c in commands]) if has_rust else float("nan")
    t_guard_rust_batch = median_ms(lambda: opsh.batch_destructive_reasons(commands)) if has_rust else float("nan")

    # Benchmark 2: Secret redaction (1,000 chunks)
    os.environ["OPENSH_DISABLE_RUST"] = "1"
    t_redact_py = median_ms(lambda: [opsh.redact_secrets(s) for s in secret_chunks])
    os.environ.pop("OPENSH_DISABLE_RUST", None)
    t_redact_rust = median_ms(lambda: [opsh.redact_secrets(s) for s in secret_chunks]) if has_rust else float("nan")

    # Benchmark 3: Context / history relevance scoring (50 queries x 2,000 items, top_k=20)
    os.environ["OPENSH_DISABLE_RUST"] = "1"
    t_score_py = median_ms(lambda: [opsh.score_context_items(q, ctx_items, top_k=20) for q in queries], rounds=5, warmup=1)
    os.environ.pop("OPENSH_DISABLE_RUST", None)
    t_score_rust = median_ms(lambda: [opsh.score_context_items(q, ctx_items, top_k=20) for q in queries], rounds=5, warmup=1) if has_rust else float("nan")

    # Benchmark 4: Shell-vs-English classifier (20,000 inputs)
    t_nl_base = median_ms(lambda: [_baseline_is_natural_language(s) for s in nl_inputs])
    t_nl_opt = median_ms(lambda: [opsh.is_natural_language(s) for s in nl_inputs])

    print(
        f"Environment: {platform.system()} {platform.machine()}, "
        f"{os.cpu_count()} vCPUs, Python {platform.python_version()}, Rust active={has_rust}"
    )
    print(f"Dataset: {len(commands)} guard commands, {len(secret_chunks)} secret chunks, "
          f"{len(queries)}x{len(ctx_items)} context scoring, {len(nl_inputs)} classifier inputs\n")
    print("| Operation | Baseline Python | Opt Python Fallback | Rust (`opensh_fast`) | Speedup vs Baseline |")
    print("| :--- | ---: | ---: | ---: | ---: |")
    print(f"| `destructive_reason` x {len(commands):,} (per-call) | {t_guard_base:.3f} ms | {t_guard_py:.3f} ms | {t_guard_rust_single:.3f} ms | **{t_guard_base / t_guard_rust_single:.2f}x** |")
    print(f"| `batch_destructive_reasons` ({len(commands):,} cmds) | {t_guard_base:.3f} ms | {t_guard_py:.3f} ms | {t_guard_rust_batch:.3f} ms | **{t_guard_base / t_guard_rust_batch:.2f}x** |")
    print(f"| `redact_secrets` x 1,000 chunks | {t_redact_py:.3f} ms | {t_redact_py:.3f} ms | {t_redact_rust:.3f} ms | **{t_redact_py / t_redact_rust:.2f}x** |")
    print(f"| `score_context_items` (50 x 2,000 items) | {t_score_py:.3f} ms | {t_score_py:.3f} ms | {t_score_rust:.3f} ms | **{t_score_py / t_score_rust:.2f}x** |")
    print(f"| `is_natural_language` x 20,000 inputs | {t_nl_base:.3f} ms | {t_nl_opt:.3f} ms | n/a (Python C-path) | **{t_nl_base / t_nl_opt:.2f}x** |")


if __name__ == "__main__":
    main()
