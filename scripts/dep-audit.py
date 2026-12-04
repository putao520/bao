#!/usr/bin/env python3
"""Dependency portfolio audit scanner (OpenSpec change dependency-portfolio-slimming).

Reads Cargo.lock + every in-tree Cargo.toml manifest and emits, deterministically:

  1. duplicate-version clusters -- every lock package name resolving to more than
     one version, classified by the owner of the constraint that creates the split
     (in-house / upstream-owned / semver-forced), with the deciding manifests and
     the lock reverse-edge blockers for each cluster version;
  2. foreign-link table -- lock packages whose manifests declare build-dependencies
     that compile (cc/cmake) or system-link (pkg-config/system-deps) foreign
     C/C++ code, plus supplementary entries from ``scripts/dep-audit-foreign-links.json``
     for crates that build foreign code without those build-dependencies
     (registry packages are inspected from the local cargo registry when
     available; coverage is reported, never fabricated).

Structured parsing only: TOML via tomllib and semver arithmetic. No keyword or
text matching is performed anywhere in this tool.

Usage:
  python3 -I scripts/dep-audit.py --format json
  python3 -I scripts/dep-audit.py --format markdown
  python3 -I scripts/dep-audit.py --root /path/to/repo --extra-links /path/to/extra.json
"""

import argparse
import json
import os
import sys
import tomllib
from pathlib import Path

# Manifests under these directories are vendored upstream mirrors: their version
# requirements track upstream releases and are not edited for portfolio slimming.
VENDORED_PREFIX = "vendor/"

# Build-dependency names whose presence means the crate's build compiles foreign
# (C/C++/asm) sources.
COMPILE_BUILD_DEPS = {"cc", "cmake"}

# Build-dependency names whose presence means the crate's build links against
# system libraries discovered via pkg-config-style probing.
SYSTEM_LINK_BUILD_DEPS = {"pkg-config", "system-deps"}

SKIP_DIR_NAMES = {
    "target", ".git", "node_modules", ".venv", "__pycache__", ".cargo",
    "results",  # bench/results artifacts
}


def _prune_dirs(dirpath, dirnames):
    """Skip build/scratch trees and every dot-directory (stale worktrees etc.)."""
    dirnames[:] = [
        d for d in dirnames
        if d not in SKIP_DIR_NAMES and not d.startswith(".")
    ]

DEP_SECTIONS = ("dependencies", "dev-dependencies", "build-dependencies")


# ---------------------------------------------------------------------------
# semver arithmetic (caret / tilde / exact / ranges / wildcards, cargo rules)
# ---------------------------------------------------------------------------

def parse_version(text):
    """Return (nums=(major,minor,patch), pre=str) for a semver string."""
    text = text.strip()
    if "+" in text:
        text = text.split("+", 1)[0]
    if "-" in text:
        core, pre = text.split("-", 1)
    else:
        core, pre = text, ""
    nums = []
    for piece in core.split("."):
        if piece == "":
            continue
        if not piece.isdigit():
            raise ValueError(f"unsupported version component {piece!r} in {text!r}")
        nums.append(int(piece))
    if len(nums) > 3:
        nums = nums[:3]
    while len(nums) < 3:
        nums.append(0)
    return (nums[0], nums[1], nums[2]), pre


def pre_cmp(a, b):
    """Compare prerelease strings; empty string = release and sorts after preres."""
    if a == b:
        return 0
    if a == "":
        return 1
    if b == "":
        return -1
    a_ids = [int(x) if x.isdigit() else x for x in a.split(".")]
    b_ids = [int(x) if x.isdigit() else x for x in b.split(".")]
    for x, y in zip(a_ids, b_ids):
        if type(x) is int and type(y) is int:
            if x != y:
                return -1 if x < y else 1
        elif type(x) is int:
            return -1
        elif type(y) is int:
            return 1
        elif x != y:
            return -1 if x < y else 1
    if len(a_ids) != len(b_ids):
        return -1 if len(a_ids) < len(b_ids) else 1
    return 0


def ver_cmp(v1, v2):
    n1, p1 = v1
    n2, p2 = v2
    if n1 != n2:
        return -1 if n1 < n2 else 1
    return pre_cmp(p1, p2)


def _specified_components(op_text):
    core = op_text.split("+", 1)[0]
    if "-" in core:
        core = core.split("-", 1)[0]
    return len([p for p in core.split(".") if p != ""])


def _caret_upper(nums, specified):
    if specified <= 1:
        return (nums[0] + 1, 0, 0)
    if nums[0] > 0:
        return (nums[0] + 1, 0, 0)
    if specified == 2:
        return (0, nums[1] + 1, 0)
    if nums[1] > 0:
        return (0, nums[1] + 1, 0)
    return (0, 0, nums[2] + 1)


def _tilde_upper(nums, specified):
    if specified <= 1:
        return (nums[0] + 1, 0, 0)
    return (nums[0], nums[1] + 1, 0)


def _exact_components_equal(nums, specified, target):
    if specified == 0:
        return True
    if nums[0] != target[0]:
        return False
    if specified == 1:
        return True
    if nums[1] != target[1]:
        return False
    if specified == 2:
        return True
    return nums[2] == target[2]


def req_matches(req, version):
    """Cargo-compatible evaluation of a version requirement against a version."""
    req = req.strip()
    if not req or req == "*":
        return version[1] == ""
    comps = [c.strip() for c in req.split(",") if c.strip()]

    if version[1] != "":
        # A prerelease candidate is admissible only when some comparator names a
        # prerelease of the exact same major.minor.patch triple (cargo rule).
        admits = False
        for comp in comps:
            text = comp
            for op in ("^", "~", "=", ">=", ">", "<=", "<"):
                if text.startswith(op):
                    text = text[len(op):].strip()
                    break
            if "*" in text or not text:
                continue
            try:
                nums, pre = parse_version(text)
            except ValueError:
                continue
            if pre != "" and nums == version[0]:
                admits = True
                break
        if not admits:
            return False

    for comp in comps:
        op = "^"
        text = comp
        for candidate in (">=", "<=", "=", ">", "<", "~", "^"):
            if text.startswith(candidate):
                op = candidate
                text = text[len(candidate):].strip()
                break

        if text == "" or text == "*":
            if version[1] != "":
                return False
            continue

        if "*" in text:
            fixed = [p for p in text.split(".") if p not in ("*", "")]
            if version[1] != "":
                return False
            if len(fixed) > 3:
                return False
            for i, piece in enumerate(fixed):
                if int(piece) != version[0][i]:
                    return False
            continue

        try:
            nums, pre = parse_version(text)
        except ValueError:
            return False
        specified = _specified_components(text)
        target = parse_version(text)

        if op == "^":
            if ver_cmp(version, target) < 0:
                return False
            upper = _caret_upper(nums, specified)
            if version[0] >= upper:
                return False
        elif op == "~":
            if ver_cmp(version, target) < 0:
                return False
            if version[0] >= _tilde_upper(nums, specified):
                return False
        elif op == "=":
            if not _exact_components_equal(version[0], specified, nums):
                return False
            if specified >= 3 and pre != "":
                return pre_cmp(version[1], pre) == 0
        elif op == ">=":
            if ver_cmp(version, target) < 0:
                return False
        elif op == ">":
            if ver_cmp(version, target) <= 0:
                return False
        elif op == "<":
            if ver_cmp(version, target) >= 0:
                return False
        elif op == "<=":
            if ver_cmp(version, target) > 0:
                return False
    return True


def version_line(version):
    """Cargo compatibility line for a parsed version."""
    nums = version[0]
    if nums[0] > 0:
        return str(nums[0])
    if nums[1] > 0:
        return "0.%d" % nums[1]
    return "0.0.%d" % nums[2]


# ---------------------------------------------------------------------------
# manifest scanning
# ---------------------------------------------------------------------------

def load_toml_checked(path, parse_errors):
    try:
        return tomllib.loads(path.read_bytes().decode("utf-8", "replace"))
    except Exception as exc:  # noqa: BLE001 - report and continue scanning
        parse_errors.append("%s: %s" % (path, exc))
        return None


def iter_manifest_paths(root):
    for dirpath, dirnames, filenames in os.walk(root):
        _prune_dirs(dirpath, dirnames)
        if "Cargo.toml" in filenames:
            yield Path(dirpath) / "Cargo.toml"


def collect_dep_sections(doc):
    """Yield (kind, dep_specs_dict) for top-level and target-scoped dep tables."""
    for kind in DEP_SECTIONS:
        table = doc.get(kind)
        if isinstance(table, dict):
            yield kind, table
    for _cfg, target in (doc.get("target") or {}).items():
        if not isinstance(target, dict):
            continue
        for kind in DEP_SECTIONS:
            table = target.get(kind)
            if isinstance(table, dict):
                yield kind, table


def normalize_dep_specs(table):
    """Yield (dep_key, spec_dict) with string reqs normalized to dicts."""
    for key, spec in table.items():
        if isinstance(spec, str):
            yield key, {"version": spec}
        elif isinstance(spec, dict):
            yield key, spec


def manifest_rel(root, path):
    try:
        return str(path.relative_to(root))
    except ValueError:
        return str(path)


class ManifestInfo:
    __slots__ = ("path", "name", "version", "doc", "vendored", "decls", "build_deps")

    def __init__(self, path, name, version, doc, vendored):
        self.path = path          # repo-relative manifest path
        self.name = name          # package name (None for virtual manifests)
        self.version = version    # resolved local version string or None
        self.doc = doc
        self.vendored = vendored
        self.decls = []           # dependency declarations (dicts)
        self.build_deps = set()


def scan_manifests(root):
    parse_errors = []
    manifests = []
    root_manifest_path = root / "Cargo.toml"
    root_doc = load_toml_checked(root_manifest_path, parse_errors) if root_manifest_path.exists() else None
    workspace_deps = {}
    workspace_package_version = None
    if root_doc is not None:
        ws = root_doc.get("workspace") or {}
        workspace_deps = ws.get("dependencies") or {}
        pkg_table = ws.get("package") or {}
        workspace_package_version = pkg_table.get("version")

    for path in iter_manifest_paths(root):
        doc = root_doc if path == root_manifest_path else load_toml_checked(path, parse_errors)
        if doc is None:
            continue
        rel = manifest_rel(root, path)
        vendored = rel.startswith(VENDORED_PREFIX)
        pkg = doc.get("package") or {}
        name = pkg.get("name")
        raw_version = pkg.get("version")
        if isinstance(raw_version, dict):
            version = workspace_package_version if raw_version.get("workspace") else None
        else:
            version = raw_version
        info = ManifestInfo(rel, name, version, doc, vendored)

        for kind, table in collect_dep_sections(doc):
            for key, spec in normalize_dep_specs(table):
                entry = {
                    "manifest": rel,
                    "kind": kind,
                    "key": key,
                    "package": spec.get("package", key),
                    "req": None,
                    "path": spec.get("path"),
                    "editable_at": None,
                    "vendored": vendored,
                }
                if spec.get("workspace") is True:
                    inherited = workspace_deps.get(key)
                    entry["editable_at"] = "Cargo.toml"
                    if isinstance(inherited, str):
                        entry["req"] = inherited
                    elif isinstance(inherited, dict):
                        entry["package"] = inherited.get("package", key)
                        entry["req"] = inherited.get("version")
                        entry["path"] = inherited.get("path")
                else:
                    entry["req"] = spec.get("version")
                if entry["req"] is not None and not isinstance(entry["req"], str):
                    entry["req"] = None
                info.decls.append(entry)
                if kind == "build-dependencies":
                    info.build_deps.add(entry["package"])

        manifests.append(info)

    # Root [workspace.dependencies] rows are declarations in their own right.
    if root_doc is not None:
        info = ManifestInfo("Cargo.toml", None, None, root_doc, False)
        for key, spec in normalize_dep_specs(workspace_deps):
            if isinstance(spec, str):
                spec = {"version": spec}
            entry = {
                "manifest": "Cargo.toml",
                "kind": "workspace",
                "key": key,
                "package": spec.get("package", key),
                "req": spec.get("version") if isinstance(spec.get("version"), str) else None,
                "path": spec.get("path"),
                "editable_at": "Cargo.toml",
                "vendored": False,
            }
            if entry["req"] is None:
                continue
            info.decls.append(entry)
        manifests.append(info)

    return manifests, parse_errors, workspace_package_version


# ---------------------------------------------------------------------------
# cluster analysis
# ---------------------------------------------------------------------------

def analyze_clusters(root, manifests, lock_packages):
    versions_by_name = {}
    for pkg in lock_packages:
        versions_by_name.setdefault(pkg["name"], set()).add(pkg["version"])

    duplicate_names = sorted(
        name for name, vers in versions_by_name.items() if len(vers) > 1
    )

    # Reverse edges: for each (name, version), which lock packages depend on it.
    dependents = {}
    for pkg in lock_packages:
        for dep_str in pkg.get("dependencies", []) or []:
            parts = dep_str.split()
            dep_name = parts[0]
            dep_ver = parts[1] if len(parts) > 1 else None
            if dep_name not in versions_by_name:
                continue
            targets = [dep_ver] if dep_ver else sorted(versions_by_name[dep_name])
            for target in targets:
                if target in versions_by_name[dep_name]:
                    dependents.setdefault((dep_name, target), []).append(
                        "%s %s" % (pkg["name"], pkg["version"])
                    )

    all_decls = [decl for m in manifests for decl in m.decls]

    clusters = []
    for name in duplicate_names:
        raw_versions = sorted(versions_by_name[name], key=lambda s: parse_version(s))
        parsed = [(v, parse_version(v)) for v in raw_versions]

        decls = [d for d in all_decls if d["package"] == name and d["req"]]
        for d in decls:
            try:
                d["_selects"] = [
                    v for v, pv in parsed if req_matches(d["req"], pv)
                ]
            except ValueError:
                d["_selects"] = []
        decls = [d for d in decls if d["_selects"]]

        lines = {}
        for v, pv in parsed:
            lines.setdefault(version_line(pv), []).append(v)

        support = {}
        for idx, d in enumerate(decls):
            for v in d["_selects"]:
                support.setdefault(version_line(parse_version(v)), set()).add(idx)

        if support:
            majority = max(
                support,
                key=lambda ln: (len(support[ln]), max(parse_version(v) for v in lines[ln]),
                                ln),
            )
        else:
            majority = version_line(parsed[-1][1])

        outlier_lines = [ln for ln in lines if ln != majority]
        inhouse_outlier = []
        upstream_outlier = []
        for ln in outlier_lines:
            for idx in support.get(ln, ()):
                (upstream_outlier if decls[idx]["vendored"] else inhouse_outlier).append(
                    (ln, idx)
                )

        if inhouse_outlier:
            classification = "in-house"
        elif upstream_outlier:
            classification = "upstream-owned"
        else:
            classification = "semver-forced"

        deciding = []
        for ln, idx in inhouse_outlier:
            d = decls[idx]
            deciding.append({
                "manifest": d["manifest"],
                "editableAt": d["editable_at"],
                "dependency": d["key"],
                "req": d["req"],
                "kind": d["kind"],
                "line": ln,
                "selects": d["_selects"],
            })

        declarencers = [
            {
                "manifest": d["manifest"],
                "editableAt": d["editable_at"],
                "dependency": d["key"],
                "req": d["req"],
                "kind": d["kind"],
                "vendored": d["vendored"],
                "selects": d["_selects"],
            }
            for d in decls
        ]

        blockers = {v: dependents.get((name, v), []) for v in raw_versions}

        clusters.append({
            "name": name,
            "versions": raw_versions,
            "lines": {ln: lines[ln] for ln in sorted(lines)},
            "majorityLine": majority,
            "classification": classification,
            "decidingManifests": deciding,
            "declarencers": declarencers,
            "blockers": blockers,
        })
    return clusters


# ---------------------------------------------------------------------------
# foreign links
# ---------------------------------------------------------------------------

def registry_manifest_roots():
    cargo_home = os.environ.get("CARGO_HOME") or str(Path.home() / ".cargo")
    src_root = Path(cargo_home) / "registry" / "src"
    if not src_root.is_dir():
        return []
    return [p for p in src_root.iterdir() if p.is_dir()]


def find_manifest_for_package(pkg, local_by_key, registry_roots):
    key = (pkg["name"], pkg["version"])
    if key in local_by_key:
        return local_by_key[key], "local"
    source = pkg.get("source") or ""
    if source.startswith("registry"):
        dirname = "%s-%s" % (pkg["name"], pkg["version"])
        for base in registry_roots:
            candidate = base / dirname / "Cargo.toml"
            if candidate.is_file():
                return candidate, "registry"
    return None, "unresolved"


def analyze_foreign_links(root, manifests, lock_packages, extra_links):
    local_by_key = {}
    for m in manifests:
        if m.name and m.version:
            local_by_key.setdefault((m.name, m.version), Path(root) / m.path)

    registry_roots = registry_manifest_roots()
    parse_errors = []
    rows = []
    unresolved = []
    inspected = 0

    seen = set()
    for pkg in lock_packages:
        key = (pkg["name"], pkg["version"])
        if key in seen:
            continue
        seen.add(key)
        manifest_path, origin = find_manifest_for_package(pkg, local_by_key, registry_roots)
        if manifest_path is None:
            category_extra = extra_links.get(pkg["name"])
            if category_extra:
                rows.append({
                    "package": pkg["name"],
                    "version": pkg["version"],
                    "origin": "extra-links",
                    "category": "compiles-foreign",
                    "evidence": category_extra,
                    "manifest": None,
                })
            else:
                unresolved.append("%s %s" % key)
            continue
        inspected += 1
        doc = load_toml_checked(manifest_path, parse_errors)
        if doc is None:
            continue
        build_deps = set()
        for kind, table in collect_dep_sections(doc):
            if kind == "build-dependencies":
                for dep_key, spec in normalize_dep_specs(table):
                    build_deps.add(spec.get("package", dep_key))
        compilers = sorted(build_deps & COMPILE_BUILD_DEPS)
        linkers = sorted(build_deps & SYSTEM_LINK_BUILD_DEPS)
        if compilers:
            rows.append({
                "package": pkg["name"],
                "version": pkg["version"],
                "origin": origin,
                "category": "compiles-foreign",
                "evidence": "build-dependencies: " + ", ".join(compilers),
                "manifest": str(manifest_path) if origin == "local" else
                            "%s %s" % (pkg["name"], pkg["version"]),
            })
            continue
        if linkers:
            rows.append({
                "package": pkg["name"],
                "version": pkg["version"],
                "origin": origin,
                "category": "links-system-libs",
                "evidence": "build-dependencies: " + ", ".join(linkers),
                "manifest": str(manifest_path) if origin == "local" else
                            "%s %s" % (pkg["name"], pkg["version"]),
            })
            continue
        extra = extra_links.get(pkg["name"])
        if extra:
            rows.append({
                "package": pkg["name"],
                "version": pkg["version"],
                "origin": origin,
                "category": "compiles-foreign",
                "evidence": extra,
                "manifest": str(manifest_path) if origin == "local" else
                            "%s %s" % (pkg["name"], pkg["version"]),
            })

    by_package = {}
    for row in rows:
        entry = by_package.setdefault(row["package"], {
            "package": row["package"],
            "versions": [],
            "origin": row["origin"],
            "category": row["category"],
            "evidences": [],
            "manifests": [],
        })
        if row["version"] not in entry["versions"]:
            entry["versions"].append(row["version"])
        if row["evidence"] not in entry["evidences"]:
            entry["evidences"].append(row["evidence"])
        if row["manifest"] and row["manifest"] not in entry["manifests"]:
            entry["manifests"].append(row["manifest"])

    foreign = sorted(by_package.values(), key=lambda e: (e["category"], e["package"]))
    return {
        "foreign": foreign,
        "coverage": {
            "lockPackages": len({(p["name"], p["version"]) for p in lock_packages}),
            "inspected": inspected,
            "registryRoots": [str(p) for p in registry_roots],
            "unresolved": unresolved,
        },
        "parseErrors": parse_errors,
    }


# ---------------------------------------------------------------------------
# output
# ---------------------------------------------------------------------------

def short_blockers(blockers, versions, limit=8):
    out = []
    for v in versions:
        names = blockers.get(v, [])
        shown = names[:limit]
        suffix = "" if len(names) <= limit else " (+%d more)" % (len(names) - limit)
        out.append("%s <- %s%s" % (v, ", ".join(shown) if shown else "(transitive only)", suffix))
    return out


def render_markdown(result):
    lines = []
    lock = result["lock"]
    lines.append("# dependency portfolio audit (scripts/dep-audit.py)")
    lines.append("")
    lines.append("- lock packages: %(packages)d" % lock)
    lines.append("- duplicate clusters: %(clusters)d (versions: %(clusterVersions)d)" % lock)
    counts = result["lock"].get("classificationCounts", {})
    lines.append("- classification: " + ", ".join("%s=%d" % (k, counts[k])
                                                   for k in sorted(counts)))
    lines.append("")
    lines.append("## Duplicate-version clusters")
    lines.append("")
    lines.append("| cluster | versions | classification | deciding manifests | blockers |")
    lines.append("|---|---|---|---|---|")
    for c in result["clusters"]:
        deciding = "<br>".join(
            "%s (%s = \"%s\")" % (d["manifest"], d["dependency"], d["req"])
            for d in c["decidingManifests"]
        ) or "-"
        blockers = "<br>".join(short_blockers(c["blockers"], c["versions"]))
        lines.append("| %s | %s | %s | %s | %s |" % (
            c["name"], ", ".join(c["versions"]), c["classification"],
            deciding, blockers))
    lines.append("")
    lines.append("## Foreign links")
    lines.append("")
    lines.append("| package | versions | origin | category | evidence |")
    lines.append("|---|---|---|---|---|")
    for row in result["foreignLinks"]["foreign"]:
        lines.append("| %s | %s | %s | %s | %s |" % (
            row["package"], ", ".join(row["versions"]), row["origin"],
            row["category"], "; ".join(row["evidences"])))
    cov = result["foreignLinks"]["coverage"]
    lines.append("")
    lines.append("coverage: inspected %d / %d lock packages; unresolved: %d" % (
        cov["inspected"], cov["lockPackages"], len(cov["unresolved"])))
    if result["manifests"].get("parseErrors"):
        lines.append("")
        lines.append("parse errors:")
        for err in result["manifests"]["parseErrors"]:
            lines.append("- %s" % err)
    return "\n".join(lines) + "\n"


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=str(Path(__file__).resolve().parent.parent),
                        help="repository root (default: this script's parent tree)")
    parser.add_argument("--format", choices=("json", "markdown"), default="json")
    parser.add_argument("--extra-links",
                        default=str(Path(__file__).resolve().parent / "dep-audit-foreign-links.json"),
                        help="supplementary foreign-build data (JSON object: package -> evidence)")
    args = parser.parse_args(argv)

    root = Path(args.root).resolve()
    lock_path = root / "Cargo.lock"
    lock = tomllib.loads(lock_path.read_bytes().decode("utf-8"))
    lock_packages = lock.get("package", [])

    extra_links = {}
    extra_path = Path(args.extra_links)
    if extra_path.is_file():
        extra_links = json.loads(extra_path.read_text())

    manifests, parse_errors, _ = scan_manifests(root)
    clusters = analyze_clusters(root, manifests, lock_packages)
    foreign = analyze_foreign_links(root, manifests, lock_packages, extra_links)

    counts = {}
    for c in clusters:
        counts[c["classification"]] = counts.get(c["classification"], 0) + 1

    result = {
        "schema": "dep-audit/1",
        "lock": {
            "path": "Cargo.lock",
            "packages": len({(p["name"], p["version"]) for p in lock_packages}),
            "clusters": len(clusters),
            "clusterVersions": sum(len(c["versions"]) for c in clusters),
            "classificationCounts": counts,
        },
        "clusters": clusters,
        "foreignLinks": foreign,
        "manifests": {
            "scanned": len(manifests),
            "parseErrors": parse_errors + foreign["parseErrors"],
        },
    }

    if args.format == "markdown":
        sys.stdout.write(render_markdown(result))
    else:
        json.dump(result, sys.stdout, indent=1, sort_keys=False)
        sys.stdout.write("\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
