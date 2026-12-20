"""Strict status aggregation shared by local checks and the smoke workflow."""

from collections import Counter
import sys

SMOKE = {"headless", "desktop", "docs", "supply-chain"}


def reject_reasons(expected, states):
    counts = Counter(key for key, _ in states)
    reasons = [f"missing: {key}" for key in sorted(expected - counts.keys())]
    reasons.extend(f"unexpected: {key}" for key in sorted(counts.keys() - expected))
    reasons.extend(f"duplicate: {key}" for key in sorted(counts) if counts[key] != 1)
    reasons.extend(f"{key}: {status or 'missing status'}" for key, status in states if status != "success")
    return reasons


def main():
    states = [tuple(item.split("=", 1)) for item in sys.argv[1:] if "=" in item]
    if len(states) != len(sys.argv) - 1:
        print("usage: smoke_result.py job=status ...", file=sys.stderr)
        return 2
    reasons = reject_reasons(SMOKE, states)
    for reason in reasons:
        print(reason, file=sys.stderr)
    if not reasons:
        print("Bootstrap smoke jobs passed (not GATE-01)")
    return int(bool(reasons))


if __name__ == "__main__":
    sys.exit(main())
