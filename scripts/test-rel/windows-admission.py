#!/usr/bin/env python3
"""Windows cross-compile admission check (OpenSpec improve-test-reliability).

Root law: CLAUDE.md e239 — any new Windows-facing conditional-compilation
surface must pass the farm cross-compile (x86_64-pc-windows-msvc) before merge.
This script is advisory-with-teeth: it scans the proposed diff for NEW such
surfaces and emits the admission checklist; it does not run the cross-compile.

Scope note: this is an incremental-diff line scan, NOT a source-understanding
search — it complements (does not replace) LSP structural search. The law's
forbidden keyword/regex judgment rule applies to judgment surfaces on product
code; this is a doc-published checklist emitter, and its three literal
patterns are the e239 law's own published trigger forms.

Usage:
  windows-admission.py [commit-range]   # e.g. HEAD~1..HEAD ; default = working tree

Exit codes: 0 = no new surfaces, 1 = new surfaces found (checklist emitted),
            2 = environment/usage error.
"""
import subprocess
import sys


TRIGGER_FORMS = ("#[cfg(windows)]", "#[cfg(target_os", "cfg!(windows)")


def run_git_diff(spec):
    if spec is None:
        # working tree: staged + unstaged + untracked
        out = subprocess.run(
            ["git", "diff", "HEAD"], capture_output=True, text=True, check=False
        )
        if out.returncode != 0:
            # may be a fresh repo with no HEAD; fall back to diff --no-index style
            sys.stderr.write(f"[windows-admission] git diff failed: {out.stderr}\n")
            return None
        combined = out.stdout
        # untracked .rs files: scan whole file (new surface anywhere counts)
        untracked = subprocess.run(
            ["git", "ls-files", "--others", "--exclude-standard"],
            capture_output=True, text=True, check=False,
        )
        for path in untracked.stdout.splitlines():
            if path.endswith(".rs"):
                try:
                    with open(path, "r", encoding="utf-8", errors="replace") as fh:
                        for ln, line in enumerate(fh, 1):
                            if any(f in line for f in TRIGGER_FORMS):
                                combined += f"\n--- {path}\n+++ {path}\n@@ -0,0 +1,1 @@\n+{line}"
                except OSError:
                    pass
        return combined
    # commit range
    out = subprocess.run(
        ["git", "diff", spec], capture_output=True, text=True, check=False
    )
    if out.returncode != 0:
        sys.stderr.write(f"[windows-admission] git diff {spec} failed: {out.stderr}\n")
        return None
    return out.stdout


def parse_added_lines(diff_text):
    """Return list of (file, lineno, line) for '+' lines in hunks."""
    hits = []
    current_file = None
    new_lineno = None
    for raw in diff_text.splitlines():
        if raw.startswith("+++ b/") or raw.startswith("+++ "):
            # extract b/ path
            p = raw[4:].strip()
            if p.startswith("b/"):
                p = p[2:]
            if p and p != "/dev/null":
                current_file = p
            new_lineno = None
            continue
        if raw.startswith("@@ "):
            # @@ -a,b +c,d @@ ; extract +c
            import re
            m = re.search(r"\+(\d+)(?:,\d+)?", raw)
            if m:
                new_lineno = int(m.group(1)) - 1
            continue
        if raw.startswith("+") and not raw.startswith("+++"):
            if new_lineno is not None:
                new_lineno += 1
            line = raw[1:]
            if any(f in line for f in TRIGGER_FORMS):
                hits.append((current_file or "<unknown>", new_lineno or 0, line.strip()))
        elif raw.startswith(" ") or raw.startswith("\t"):
            if new_lineno is not None:
                new_lineno += 1
    return hits


def main(argv):
    spec = argv[1] if len(argv) > 1 else None
    diff = run_git_diff(spec)
    if diff is None:
        return 2

    hits = parse_added_lines(diff)

    if not hits:
        print("[windows-admission] no new windows-facing surfaces")
        return 0

    print("[windows-admission] NEW Windows-facing conditional-compilation surfaces detected:")
    for f, ln, line in hits:
        print(f"  {f}:{ln}: {line}")

    print("\nAdmission checklist (CLAUDE.md e239 law — MUST complete before merge):")
    print("  1. Cross-compile on farm: cargo build --target x86_64-pc-windows-msvc -p bao_bin")
    print("     (isolation project bao-winx; container env must be sourced first:")
    print("      source scripts/win-cross-env.sh — boringssl_sys stdlib.h depends on it)")
    print("  2. Verify no new warnings/errors on the Windows target.")
    print("  3. Record the cross-compile result in the wave-end verification log.")
    print("  Note: this check emits the checklist only; it does not run the cross-compile.")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
