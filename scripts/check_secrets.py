"""Scan a specified Git range and prove that a synthetic fixture is refused."""

from pathlib import Path
import secrets
import subprocess
import sys
from tempfile import TemporaryDirectory


def run(command, content=None):
    print("running:", subprocess.list2cmdline(command), flush=True)
    return subprocess.run(command, input=content, check=False).returncode


def main():
    if len(sys.argv) != 3:
        print("usage: check_secrets.py <base-commit> <head-commit>", file=sys.stderr)
        return 2
    base, head = [subprocess.check_output(["git", "rev-parse", "--verify", f"{ref}^{{commit}}"], text=True).strip()
                  for ref in sys.argv[1:]]
    if base == head:
        print("secret check requires a nonempty commit range", file=sys.stderr)
        return 2
    if subprocess.run(["git", "merge-base", "--is-ancestor", base, head], check=False).returncode:
        print("base must be an ancestor of head", file=sys.stderr)
        return 2
    prefix = ["gitleaks", "--no-banner", "--redact=100", "--exit-code=19"]
    status = run([*prefix, "git", f"--log-opts=--diff-merges=first-parent {base}..{head}", "."])
    if status:
        return status
    # Include merge-only history even if later removed. Separately scan the actual
    # final tree delta so admission does not rely on history traversal alone.
    net_diff = subprocess.check_output([
        "git", "diff", "--no-ext-diff", "--no-textconv", "--text", "--unified=0", base, head, "--",
    ])
    status = run([*prefix, "stdin"], net_diff)
    if status:
        return status
    with TemporaryDirectory(prefix="projectsight-gitleaks-") as temp:
        # Random, never-issued value matching a known rule; never commit or print it.
        marker = "".join(("gh", "p_", secrets.token_hex(18)))
        (Path(temp) / "fixture.txt").write_text(f'token = "{marker}"\n', encoding="utf-8")
        status = run([*prefix, "dir", temp])
        stdin_status = run([*prefix, "stdin"], f'+token = "{marker}"\n'.encode())
    if status != 19 or stdin_status != 19:
        print(f"expected fixture detection (exit 19), got dir={status}, stdin={stdin_status}", file=sys.stderr)
        return 1
    print("Isolated synthetic fixture rejected (exit 19); scan output redacted")
    return 0


if __name__ == "__main__":
    sys.exit(main())
