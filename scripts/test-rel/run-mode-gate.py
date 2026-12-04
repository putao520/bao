#!/usr/bin/env python3
"""Run-mode gate (OpenSpec improve-test-reliability).

Fail-closed thin gates for two documented test-invocation misuse patterns:
  a) plain `cargo test` on a heavy-engine crate without --test-threads=1
     (libtest default multithreading conflicts with the in-process engine
     singleton — CLAUDE.md 测试运行纪律)
  b) WPT campaign driven by a binary not built with the `test-ci` profile
     (dev-profile binaries produce false TIMEOUT/CRASH, B1 six-cell record)

Usage:
  run-mode-gate.py cargo-test <full cargo test command line...>
  run-mode-gate.py wpt-binary <binary-path>

Exit codes: 0 = compliant, 1 = misuse detected (fail-closed), 2 = usage error.
This gate only inspects the invocation; it never reroutes or alters semantics.
"""
import sys

# Package-name spellings for the 7 heavy-engine crates (both underscore and
# hyphen forms: cargo package names and nextest filter spellings differ).
HEAVY_CRATES = {
    "bun_runtime", "bun-runtime",
    "bao_browser", "bao-browser",
    "bao_stealth", "bao-stealth",
    "cdp-server",
    "bao_engine", "bao-engine",
    "bao_cdp", "bao-cdp",
    "bao_cdp_client", "bao-cdp-client",
}


def _has_single_thread_flag(args):
    """Accept both --test-threads=1 and --test-threads 1 forms."""
    if "--test-threads=1" in args:
        return True
    for i, a in enumerate(args):
        if a == "--test-threads" and i + 1 < len(args) and args[i + 1] == "1":
            return True
    return False


def check_cargo_test(args):
    targets = []
    for i, a in enumerate(args):
        if a == "-p" and i + 1 < len(args):
            targets.append(args[i + 1])
    heavy_hits = [t for t in targets if t in HEAVY_CRATES]
    if heavy_hits and not _has_single_thread_flag(args):
        sys.stderr.write(
            "[run-mode-gate] REJECTED: plain `cargo test` on heavy-engine crate(s) "
            + ", ".join(heavy_hits)
            + " without --test-threads=1.\n"
              "  libtest default multithreading conflicts with the per-process engine "
              "singleton (suite binaries). Sanctioned forms:\n"
              "    - scoped nextest:   cargo nt -p <crate> [-E '<filterset>']\n"
              "    - batch/regression: cargo nextest run --cargo-profile test-ci\n"
              "    - plain cargo test: append -- --test-threads=1\n"
        )
        return 1
    return 0


def check_wpt_binary(path):
    # WPT baseline binary contract: opt build via `cargo build --profile
    # test-ci -p bao_bin` lands under <CARGO_TARGET_DIR>/test-ci/; dev-profile
    # binaries under debug/ produce false TIMEOUT/CRASH on heavy DOM tests.
    if "/test-ci/" not in path.replace("\\", "/"):
        sys.stderr.write(
            "[run-mode-gate] REJECTED: WPT binary is not a test-ci profile build.\n"
            f"  binary: {path}\n"
            "  rebuild with: cargo build --profile test-ci -p bao_bin "
            "(private CARGO_TARGET_DIR to avoid lock contention)\n"
        )
        return 1
    return 0


def main(argv):
    if len(argv) < 2:
        sys.stderr.write(__doc__)
        return 2
    mode = argv[1]
    if mode == "cargo-test":
        if len(argv) < 3:
            sys.stderr.write("usage: run-mode-gate.py cargo-test <cargo test command line...>\n")
            return 2
        return check_cargo_test(argv[2:])
    if mode == "wpt-binary":
        if len(argv) != 3:
            sys.stderr.write("usage: run-mode-gate.py wpt-binary <binary-path>\n")
            return 2
        return check_wpt_binary(argv[2])
    sys.stderr.write(f"unknown mode: {mode}\n" + __doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
