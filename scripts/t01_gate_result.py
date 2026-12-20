"""Summarize T01 evidence against the frozen expected-instance manifest.

This checks completeness and integrity, not the truth of test reports or sign-off.
The index and all raw logs live outside the input tree. Each index entry contains
id, version, command, environment, status, exit_code and, for PASS, log + sha256.
"""

import argparse
import hashlib
import json
from pathlib import Path
import re
import sys


def verify(version, instances, entries, evidence_root):
    errors = []
    expected = {item["id"]: item for item in instances}
    if not expected or len(expected) != len(instances):
        return ["expected manifest is empty or has duplicate ids"]
    if not re.fullmatch(r"(?:git:[0-9a-f]{40}|snapshot:[0-9a-f]{64})", version):
        return ["expected git:<SHA-1> or snapshot:<SHA-256> version"]
    seen = set()
    used_logs = set()
    for item in entries:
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
        if item.get("status") != "PASS" or type(item.get("exit_code")) is not int or item["exit_code"] != 0:
            errors.append(f"{key}: {item.get('status', 'missing status')} (exit {item.get('exit_code')})")
            continue
        relative = Path(item.get("log", ""))
        source = (evidence_root / relative).resolve()
        if relative.is_absolute() or not source.is_relative_to(evidence_root) or not source.is_file():
            errors.append(f"{key}: missing raw log or path outside evidence directory")
            continue
        if source in used_logs:
            errors.append(f"{key}: raw log reused by a different instance")
            continue
        used_logs.add(source)
        with source.open("rb") as log:
            try:
                identity = json.loads(log.readline(65536))
            except ValueError:
                errors.append(f"{key}: missing raw-log identity header")
                continue
            fields = ("id", "version", "command", "environment", "status", "exit_code")
            if (not isinstance(identity, dict) or type(identity.get("exit_code")) is not int
                    or any(identity.get(field) != item.get(field) for field in fields)):
                errors.append(f"{key}: raw-log identity does not match the entry")
                continue
            if not log.read(1):
                errors.append(f"{key}: missing raw output after identity header")
                continue
            log.seek(0)
            actual = hashlib.file_digest(log, "sha256").hexdigest()
        if actual != item.get("sha256"):
            errors.append(f"{key}: log digest mismatch")
    errors.extend(f"{key}: missing result" for key in sorted(expected.keys() - seen))
    return errors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version", help="git:<SHA> or snapshot:<SHA-256>")
    parser.add_argument("index", type=Path, help="JSON result list; log paths relative to this file")
    args = parser.parse_args()
    manifest = Path(__file__).with_name("t01_gate_instances.json")
    try:
        instances = json.loads(manifest.read_text(encoding="utf-8"))
        entries = json.loads(args.index.read_text(encoding="utf-8"))
        errors = verify(args.version, instances, entries, args.index.resolve().parent)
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
