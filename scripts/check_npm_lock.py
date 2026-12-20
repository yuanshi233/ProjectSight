"""Check source and integrity entries of the committed desktop npm lock."""

import base64
import binascii
import json
from pathlib import Path
import sys
from urllib.parse import urlsplit


def errors_for(lock):
    packages = lock.get("packages", {})
    if lock.get("lockfileVersion") != 3 or "" not in packages or len(packages) < 2:
        yield "expected npm lockfile version 3 with a root and registry dependencies"
        return
    for path, entry in packages.items():
        if not path:
            continue
        resolved = urlsplit(entry.get("resolved", ""))
        if (not path.startswith("node_modules/") or entry.get("link") or not entry.get("version")
                or resolved.scheme != "https" or resolved.netloc != "registry.npmjs.org"
                or resolved.query or resolved.fragment or not resolved.path.endswith(".tgz")):
            yield f"{path}: expected a versioned HTTPS public npm registry tarball"
        algo, _, value = entry.get("integrity", "").partition("-")
        try:
            valid = algo == "sha512" and len(base64.b64decode(value, validate=True)) == 64
        except binascii.Error:
            valid = False
        if not valid:
            yield f"{path}: missing or invalid SHA-512 integrity"


def main():
    path = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("apps/desktop/package-lock.json")
    lock = json.loads(path.read_text(encoding="utf-8"))
    errors = list(errors_for(lock))
    for error in errors:
        print(f"{path}: {error}", file=sys.stderr)
    if not errors:
        print(f"{path}: checked {len(lock['packages']) - 1} npm registry entries")
    return int(bool(errors))


if __name__ == "__main__":
    sys.exit(main())
