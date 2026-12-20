"""Summarize T01 evidence against the frozen expected-instance manifest.

This checks completeness and integrity, not the truth of test reports or sign-off.
The index and all raw logs live outside the input tree. Each index entry contains
id, version, command, environment, status, exit_code and, for PASS, log + sha256.
"""

import argparse
import hashlib
import json
from pathlib import Path, PureWindowsPath
import re
import shlex
import sys

SILENT_COMMANDS = {"RUST-FMT.workspace", "DOCS.diff", "WEB-LINT.typescript"}

WIN = "windows-11-26h2-x64-native"
LINUX = "ubuntu-24.04-x64-native"
HEADLESS = "ubuntu-24.04-x64-no-gui"


def native_scope(info):
    if info["hosted_indicators"] or info["machine"].lower() not in ("amd64", "x86_64"):
        return None
    if (info["os"] == "Windows" and info.get("DisplayVersion") == "26H2"
            and info.get("InstallationType") == "Client" and int(info["CurrentBuildNumber"]) == 26300):
        return WIN
    distro = info.get("distribution", {})
    if info["os"] == "Linux" and distro.get("ID") == "ubuntu" and distro.get("VERSION_ID") == "24.04" and not (info["wsl"] or info["container"]):
        return LINUX
    return None


def split_command(template, base, head):
    cwd = Path(".")
    if template.startswith("cd apps/desktop; "):
        cwd = Path("apps/desktop")
        template = template.removeprefix("cd apps/desktop; ")
    return cwd, [base if arg == "<base>" else head if arg == "<head>" else arg for arg in shlex.split(template)]




def assert_raw_result(key, output, identity):
    if key.startswith("RUST-TEST."):
        tests = [int(n) for n in re.findall(rb"test result: ok\. (\d+) passed", output)]
        if sum(tests) < 1 or b"test result: FAILED" in output:
            raise ValueError("no successful Rust tests or a failing test summary")
    if key == "DOCS.regression" and (not re.search(rb"Ran [1-9]\d* tests? in", output) or
                                     not re.search(rb"^OK\s*$", output, re.M)):
        raise ValueError("documentation regression report missing or contains skips")
    if key == "WEB-TEST.component" and not re.search(rb"^(?:# |[^\x00-\x7f]+ )?pass [1-9]\d*\s*$", output, re.M):
        raise ValueError("no successful web tests")
    if key.startswith(("RUST-BUILD.", "TAURI-BUILD.")) or key == "WEB-BUILD.vite":
        artifacts = identity.get("artifacts_sha256")
        if not artifacts or any(not re.fullmatch(r"[a-f0-9]{64}", digest) for digest in artifacts.values()):
            raise ValueError("missing build artifact digests")
    if key == "RUST-BUILD.ubuntu-no-gui" and (b"--- ldd CLI ---" not in output or
            any(name in output.split(b"--- ldd CLI ---", 1)[1].lower() for name in
                (b"not found", b"webkit", b"libgtk", b"libx11", b"libwayland", b"libsqlite"))):
        raise ValueError("missing or invalid native CLI linkage output")


def check_capture(identity, root, version, pins, runs):
    if root not in runs:
        path = (root / "run.json").resolve(strict=True)
        if not path.is_relative_to(root):
            raise ValueError("run record outside evidence directory")
        payload = path.read_bytes()
        runs[root] = json.loads(payload), hashlib.sha256(payload).hexdigest()
    run, run_hash = runs[root]
    host = run["host"]
    scope = native_scope(host)
    environment = identity["environment"]
    if (identity.get("run_sha256") != run_hash or identity.get("host") != host or not scope
            or run.get("mode") != "local" or run.get("native_attested") is not True or run.get("offline") is not False
            or run.get("version") != version or identity.get("base") != run.get("base")
            or not re.fullmatch(r"[0-9a-f]{40}", run.get("base", "")) or run["base"] == version[4:]
            or run.get("native_scope") != scope or not run.get("notes")
            or any(run.get(key) != expected for key, expected in pins.items())
            or identity.get("manifest_sha256") != pins["manifest_sha256"]
            or identity.get("observed_status") != "PASS" or identity.get("cancelled") is not False
            or type(identity.get("output_bytes")) is not int):
        raise ValueError("run metadata does not bind a supported local capture")
    if (environment not in ("local-supported", scope) and not (
            environment == HEADLESS and scope == LINUX and run.get("no_gui_attested") is True
            and not host["gui_indicators"] and identity.get("cargo_target_dir") == "target/ubuntu-no-gui")):
        raise ValueError("wrong actual environment for this instance")
    tools = run.get("tools", {})
    locks = run.get("lock_sha256", {})
    if set(locks) != {"Cargo.lock", "apps/desktop/package-lock.json"} or any(
            not re.fullmatch(r"[a-f0-9]{64}", value) for value in locks.values()):
        raise ValueError("lock digests are missing")
    key = identity["id"]
    required_tools = {"git", "python"}
    if key.startswith(("RUST-", "TAURI-BUILD.", "ARCH.", "DEP-LOCK.cargo-deny", "DOCS.cli-version")):
        required_tools.update(("cargo", "rustc"))
    if key.startswith("WEB-") or key == "DEP-LOCK.npm-audit":
        required_tools.update(("node", "npm"))
    if key.startswith("DEP-LOCK.cargo-deny"):
        required_tools.add("cargo-deny")
    if key.startswith("SECRET."):
        required_tools.add("gitleaks")
    for name in required_tools:
        tool = tools.get(name, {})
        if type(tool.get("exit_code")) is not int or tool["exit_code"] != 0 or not tool.get("output", "").strip():
            raise ValueError(f"missing tool identity: {name}")
    if environment == HEADLESS:
        inventory = (root / "headless-packages.log").resolve(strict=True)
        if (not inventory.is_relative_to(root) or not inventory.is_file() or not inventory.stat().st_size
                or hashlib.sha256(inventory.read_bytes()).hexdigest() != run.get("headless_inventory_sha256")):
            raise ValueError("missing headless package inventory")
    cwd, template = split_command(identity["command"], run["base"], version[4:])
    argv = identity.get("actual_argv")
    if not isinstance(argv, list) or not argv or argv[1:] != template[1:] or identity.get("cwd") != cwd.as_posix():
        raise ValueError("executed command does not match the instance")
    exe = PureWindowsPath(argv[0]).name.lower().removesuffix(".exe").removesuffix(".cmd")
    if exe != template[0] and not (template[0] == "python" and re.fullmatch(r"python3(?:\.\d+)?", exe)):
        raise ValueError("executed program does not match the instance")



def verify(version, instances, entries, evidence_root, source_dirs=None, capture_pins=None):
    errors = []
    expected = {item["id"]: item for item in instances}
    if not expected or len(expected) != len(instances):
        return ["expected manifest is empty or has duplicate ids"]
    if not re.fullmatch(r"(?:git:[0-9a-f]{40}|snapshot:[0-9a-f]{64})", version):
        return ["expected git:<SHA-1> or snapshot:<SHA-256> version"]
    seen = set()
    used_logs = set()
    runs = {}
    verified = set()
    for item, root in zip(entries, source_dirs or [evidence_root] * len(entries), strict=True):
        key = item["id"]
        if key in seen:
            errors.append(f"{key}: duplicate result")
            continue
        seen.add(key)
        if key not in expected:
            errors.append(f"{key}: unexpected result")
            continue
        if item.get("version") != version:
            errors.append(f"{key}: version mismatch")
        if any(item.get(field) != expected[key][field] for field in ("command", "environment")):
            errors.append(f"{key}: command or environment does not match the manifest")
        if (item.get("mode", "local") != "local" or item.get("cancelled", False) is not False
                or item.get("status") != "PASS" or type(item.get("exit_code")) is not int or item["exit_code"] != 0):
            errors.append(f"{key}: {item.get('status', 'missing status')} (exit {item.get('exit_code')})")
            continue
        relative = Path(item.get("log", ""))
        source = (root / relative).resolve()
        if relative.is_absolute() or not source.is_relative_to(root) or not source.is_file():
            errors.append(f"{key}: missing raw log or path outside evidence directory")
            continue
        stat = source.stat()
        identity_key = (stat.st_dev, stat.st_ino) if stat.st_ino else source
        if identity_key in used_logs:
            errors.append(f"{key}: raw log reused by a different instance")
            continue
        used_logs.add(identity_key)
        with source.open("rb") as log:
            try:
                identity = json.loads(log.readline(65536))
            except ValueError:
                errors.append(f"{key}: missing raw-log identity header")
                continue
            fields = ("id", "version", "command", "environment", "status", "exit_code", "mode", "cancelled")
            if (not isinstance(identity, dict) or type(identity.get("exit_code")) is not int
                    or any(identity.get(field) != item.get(field) for field in fields)):
                errors.append(f"{key}: raw-log identity does not match the entry")
                continue
            output_size = stat.st_size - log.tell()
            declared_size = identity.get("output_bytes")
            if "output_bytes" in identity and (type(declared_size) is not int or output_size != declared_size):
                errors.append(f"{key}: raw output byte count mismatch")
                continue
            if output_size == 0 and not (key in SILENT_COMMANDS and declared_size == 0
                                         and item.get("mode") == "local" and identity.get("actual_argv")):
                errors.append(f"{key}: missing raw output after identity header")
                continue
            if capture_pins is not None:
                try:
                    check_capture(identity, root, version, capture_pins, runs)
                    assert_raw_result(key, log.read(), identity)
                except (OSError, ValueError, KeyError, TypeError, AttributeError) as error:
                    errors.append(f"{key}: invalid run capture: {error}")
                    continue
            log.seek(0)
            actual = hashlib.file_digest(log, "sha256").hexdigest()
        if actual != item.get("sha256"):
            errors.append(f"{key}: log digest mismatch")
        else:
            verified.add((root, key))
    if capture_pins is not None:
        for root, key in tuple(verified):
            for prerequisite in expected[key].get("requires", []):
                if (root, prerequisite) in verified:
                    continue
                # Selective platform captures put non-selected prereqs in a separate index.
                support = (root / "prerequisites.json").resolve()
                try:
                    if not support.is_relative_to(root):
                        raise ValueError("prerequisite index outside evidence directory")
                    records = json.loads(support.read_text(encoding="utf-8"))
                    needed = {prerequisite, *expected[prerequisite].get("requires", [])}
                    subset = [dict(expected[name]) for name in needed]
                    if any(set(row.get("requires", [])) - needed for row in subset):
                        raise ValueError("incomplete prerequisite graph")
                    matches = [row for row in records if row["id"] in needed]
                    problems = verify(version, subset, matches, root, capture_pins=capture_pins)
                    if problems:
                        raise ValueError("; ".join(problems))
                except (OSError, ValueError, KeyError, TypeError) as error:
                    errors.append(f"{key}: missing valid same-run prerequisite {prerequisite}: {error}")
    if runs:
        first, _ = next(iter(runs.values()))
        if any(run.get("base") != first.get("base") or run.get("lock_sha256") != first.get("lock_sha256")
               for run, _ in runs.values()):
            errors.append("run records disagree on the acceptance base or lock digests")
    errors.extend(f"{key}: missing result" for key in sorted(expected.keys() - seen))
    return errors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version", help="git:<SHA>; snapshot capture is not yet implemented")
    parser.add_argument("index", nargs="+", type=Path, help="one or more JSON result lists; log paths relative to each index")
    args = parser.parse_args()
    if not re.fullmatch(r"git:[0-9a-f]{40}", args.version):
        parser.error("formal summary requires git:<full SHA>; non-Git snapshots require independent verification")
    manifest = Path(__file__).with_name("t01_gate_instances.json")
    try:
        instances = json.loads(manifest.read_text(encoding="utf-8"))
        records = [(entry, index.resolve().parent) for index in args.index
                   for entry in json.loads(index.read_text(encoding="utf-8"))]
        pins = {key: hashlib.sha256(path.read_bytes()).hexdigest() for key, path in (
            ("manifest_sha256", manifest), ("capture_sha256", manifest.with_name("run_t01_gate.py")),
            ("summary_sha256", Path(__file__)),
        )}
        errors = verify(args.version, instances, [entry for entry, _ in records], None,
                        [root for _, root in records], pins)
    except (OSError, ValueError, TypeError, KeyError, AttributeError) as error:
        print(f"Invalid gate evidence: {error}", file=sys.stderr)
        return 2
    for error in errors:
        print(error, file=sys.stderr)
    if errors:
        return 1
    print(f"{len(instances)} complete matching result records; independent verification and sign-off still required")
    return 0


if __name__ == "__main__":
    sys.exit(main())
