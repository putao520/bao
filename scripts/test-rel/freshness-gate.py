#!/usr/bin/env python3
"""Test binary freshness gate (OpenSpec improve-test-reliability).

Root cause targeted: the stale-binary fake-green class — a batch run reports
green from binaries that predate the newest source change (memory archive:
test-binary-staleness-class). Fail-closed: stale binaries block the run with
rebuild instructions; they are never allowed to report green as evidence.

Usage:
  freshness-gate.py --binary <path> [--binary <path> ...] <source-dir> [<source-dir> ...]

Binary paths may be absolute or relative to $CARGO_TARGET_DIR (the build
directory is env-injected on this farm; it is never guessed).

Exit codes: 0 = fresh, 1 = stale binary detected, 2 = environment/usage error.
"""
import os
import sys


def newest_source_mtime(root):
    """Max mtime over *.rs under root (recursive). Missing dir -> None."""
    newest = None
    for dirpath, _dirnames, filenames in os.walk(root):
        for name in filenames:
            if name.endswith(".rs"):
                try:
                    m = os.stat(os.path.join(dirpath, name)).st_mtime
                except OSError:
                    continue
                if newest is None or m > newest:
                    newest = m
    return newest


def main(argv):
    binaries = []
    dirs = []
    i = 1
    while i < len(argv):
        if argv[i] == "--binary":
            if i + 1 >= len(argv):
                sys.stderr.write("--binary requires a path\n")
                return 2
            binaries.append(argv[i + 1])
            i += 2
        else:
            dirs.append(argv[i])
            i += 1

    if not binaries or not dirs:
        sys.stderr.write(
            "usage: freshness-gate.py --binary <path> [...] <source-dir> [...]\n"
        )
        return 2

    target_dir = os.environ.get("CARGO_TARGET_DIR")
    if not target_dir:
        sys.stderr.write(
            "[freshness-gate] CARGO_TARGET_DIR is not set. The build directory is "
            "env-injected on this farm; refusing to guess a default (fail-closed).\n"
        )
        return 2

    newest_src = None
    for d in dirs:
        m = newest_source_mtime(d)
        if m is None:
            sys.stderr.write(f"[freshness-gate] no *.rs found under {d}\n")
            return 2
        if newest_src is None or m > newest_src:
            newest_src = m

    stale = []
    for b in binaries:
        path = b if os.path.isabs(b) else os.path.join(target_dir, b)
        if not os.path.exists(path):
            sys.stderr.write(f"[freshness-gate] binary not found: {path}\n")
            return 2
        bmtime = os.stat(path).st_mtime
        if bmtime < newest_src:
            stale.append((path, bmtime))

    if stale:
        sys.stderr.write(
            "[freshness-gate] STALE test binary detected — refusing to run "
            "(stale binaries may report fake green).\n"
        )
        for path, _m in stale:
            sys.stderr.write(f"  stale binary: {path}\n")
        sys.stderr.write(
            "  newest source mtime exceeds the binary build time; rebuild first, e.g.\n"
            "    cargo build --profile test-ci -p <crate>   (or cargo nt, which builds)\n"
        )
        return 1

    print("[freshness-gate] all test binaries are fresh")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
