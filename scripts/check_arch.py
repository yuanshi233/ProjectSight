"""Verify the three-crate adapter boundary against resolved Cargo metadata."""

import json
from pathlib import Path
import subprocess
import sys

MEMBERS = {
    "projectsight-core": "crates/core",
    "projectsight-cli": "crates/cli",
    "projectsight-desktop": "apps/desktop/src-tauri",
}
HEADLESS = {"projectsight-core", "projectsight-cli"}


def violations(metadata):
    packages = {package["id"]: package for package in metadata["packages"]}
    root = Path(metadata["workspace_root"])
    members = {key: packages[key]["name"] for key in metadata["workspace_members"]}
    if len(members) != len(MEMBERS) or set(members.values()) != MEMBERS.keys():
        return ["workspace must contain exactly Core, CLI and Desktop"]
    errors = []
    for key, name in members.items():
        expected = root / MEMBERS[name] / "Cargo.toml"
        if Path(packages[key]["manifest_path"]) != expected:
            errors.append(f"{name}: expected manifest at {expected}")
    if set(metadata["workspace_default_members"]) != {
        key for key, name in members.items() if name in HEADLESS
    }:
        errors.append("default workspace members must be Core and CLI only")

    nodes = {node["id"]: node["dependencies"] for node in metadata["resolve"]["nodes"]}
    ids = {name: key for key, name in members.items()}
    for name, key in ids.items():
        actual = {members[dep] for dep in nodes[key] if dep in members}
        expected = set() if name == "projectsight-core" else {"projectsight-core"}
        if actual != expected:
            errors.append(f"{name}: workspace edges {sorted(actual)}, expected {sorted(expected)}")
    for name in sorted(HEADLESS):
        pending = [ids[name]]
        visited = set()
        while pending:
            key = pending.pop()
            if key in visited:
                continue
            visited.add(key)
            dep = packages[key]["name"]
            if dep.startswith(("tauri", "wry", "webkit2gtk", "webview2", "projectsight-desktop")):
                errors.append(f"{name}: headless dependency reaches {dep}")
            pending.extend(nodes[key])
    return errors


def main():
    command = ["cargo", "metadata", "--locked", "--format-version", "1"]
    if len(sys.argv) == 2:
        metadata = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
    elif len(sys.argv) == 1:
        metadata = json.loads(subprocess.check_output(command))
    else:
        print("usage: check_arch.py [cargo-metadata.json]", file=sys.stderr)
        return 2
    errors = violations(metadata)
    if errors:
        for error in errors:
            print(error, file=sys.stderr)
        return 1
    print("Workspace boundary verified for default features (including build/test dependencies)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
