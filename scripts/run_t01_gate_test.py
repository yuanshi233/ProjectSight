"""Isolated runner/aggregator regressions; these logs are not T01 product evidence."""

import hashlib
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from run_t01_gate import capture, git, verify_inputs, write_json
from t01_gate_result import LINUX, WIN, native_scope, verify

VERSION = "git:" + "1" * 40
BASE = "2" * 40
NATIVE = {"os": "Linux", "machine": "x86_64", "hosted_indicators": [], "gui_indicators": [],
          "distribution": {"ID": "ubuntu", "VERSION_ID": "24.04"}, "wsl": False, "container": False}
PINS = {"manifest_sha256": "test fixture", "capture_sha256": "test fixture", "summary_sha256": "test fixture"}


class GateCaptureTests(unittest.TestCase):
    def test_native_scope_never_accepts_hosted_wsl_or_wrong_release(self):
        self.assertEqual(native_scope(NATIVE), LINUX)
        for delta in ({"hosted_indicators": ["GITHUB_ACTIONS"]}, {"wsl": True}, {"container": True},
                      {"machine": "aarch64"}, {"distribution": {"ID": "ubuntu", "VERSION_ID": "26.04"}}):
            self.assertIsNone(native_scope(NATIVE | delta))
        windows = dict(NATIVE, os="Windows", DisplayVersion="26H2", InstallationType="Client", CurrentBuildNumber="26300")
        self.assertEqual(native_scope(windows), WIN)
        for delta in ({"DisplayVersion": "25H2"}, {"CurrentBuildNumber": "19045"}, {"InstallationType": "Server"}):
            self.assertIsNone(native_scope(windows | delta | {"distribution": {}}))

    def test_real_child_output_for_success_failure_cancellation_and_preflight(self):
        with TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            evidence = root / "logs"
            evidence.mkdir()
            base_run = dict(PINS, version=VERSION, base=BASE, offline=False, mode="local", host=NATIVE,
                            native_attested=True, native_scope=LINUX, notes="test fixture only",
                            lock_sha256={"Cargo.lock": "a" * 64, "apps/desktop/package-lock.json": "b" * 64},
                            tools={name: {"exit_code": 0, "output": "test tool identity"} for name in ("git", "python", "cargo", "rustc")})
            env = dict(os.environ, CARGO_TARGET_DIR=str(root / "target"))

            def attempt(name, source, **delta):
                execution = base_run | delta
                write_json(evidence / "run.json", execution)
                row = {"id": name, "command": f"python -c {source!r}", "environment": "local-supported"}
                result = capture(row, VERSION, execution, root, evidence, env, ["python", "-c", source], Path("."), False)
                return row, result

            ok, good = attempt("fixture.good", "import sys; sys.stdout.buffer.write(bytes((255,10)))")
            blob = (evidence / good["log"]).read_bytes()
            identity, output = blob.split(b"\n", 1)
            self.assertEqual(output, b"\xff\n")
            self.assertEqual(good["sha256"], hashlib.sha256(blob).hexdigest())
            self.assertEqual(json.loads(identity)["output_bytes"], 2)
            self.assertEqual(verify(VERSION, [ok], [good], evidence, capture_pins=PINS), [])
            required = {**ok, "requires": ["fixture.missing"]}
            prerequisite = {**ok, "id": "fixture.missing"}
            rejected = verify(VERSION, [required, prerequisite], [good], evidence, capture_pins=PINS)
            self.assertTrue(any("missing valid same-run prerequisite" in reason for reason in rejected), rejected)
            self.assertTrue(verify(VERSION, [ok], [], evidence, capture_pins=PINS))
            self.assertTrue(verify("git:" + "3" * 40, [ok], [good], evidence, capture_pins=PINS))
            self.assertTrue(verify(VERSION, [ok], [good | {"exit_code": False}], evidence, capture_pins=PINS))
            self.assertTrue(verify(VERSION, [ok], [good | {"exit_code": 23}], evidence, capture_pins=PINS))
            other = dict(ok, id="fixture.other")
            self.assertIn("raw log reused", "\n".join(verify(
                VERSION, [ok, other], [good, good | {"id": other["id"]}], evidence)))
            (evidence / "copy.log").write_bytes(blob)
            self.assertIn("raw-log identity", "\n".join(verify(VERSION, [other], [good | {
                "id": other["id"], "log": "copy.log",
            }], evidence)))
            for name, code, mode, expected, cancelled in (
                    ("fixture.failure", 23, "local", "FAIL", False),
                    ("fixture.cancel", 130, "local", "NOT TESTED", True),
                    ("fixture.preflight", 0, "preflight", "NOT TESTED", False)):
                with self.subTest(name=name):
                    row, result = attempt(name, f"print(42); raise SystemExit({code})", mode=mode)
                    self.assertEqual((result["status"], result["exit_code"], result["cancelled"]), (expected, code, cancelled))
                    self.assertTrue(verify(VERSION, [row], [result], evidence))
                    self.assertTrue(verify(VERSION, [row], [result | {"status": "PASS", "exit_code": 0}],
                                           evidence, capture_pins=PINS))
            silent, result = attempt("RUST-FMT.workspace", "pass")
            self.assertEqual(verify(VERSION, [silent], [result], evidence, capture_pins=PINS), [])
            ordinary, result = attempt("fixture.empty", "pass")
            self.assertEqual((result["status"], result["exit_code"]), ("FAIL", 0))
            self.assertTrue(verify(VERSION, [ordinary], [result], evidence))

    def test_checkout_rejects_wrong_head_untracked_and_unexpected_ignored_inputs(self):
        with TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            git(root, "init", "-q")
            (root / ".gitignore").write_text("*.local\n/target/\n", encoding="utf-8")
            git(root, "add", ".gitignore")
            git(root, "-c", "user.name=Gate Fixture", "-c", "user.email=fixture@example.invalid",
                "-c", "core.hooksPath=/dev/null", "commit", "-qm", "fixture")
            head = git(root, "rev-parse", "HEAD")
            with self.assertRaisesRegex(ValueError, "HEAD"):
                verify_inputs(root, "0" * 40)
            (root / "target").mkdir()
            (root / "target/compiled").touch()
            verify_inputs(root, head, {"target/"})
            for name in ("not-tracked", "ignored.local"):
                file = root / name
                file.touch()
                with self.assertRaisesRegex(ValueError, "non-output inputs"):
                    verify_inputs(root, head, {"target/"})
                file.unlink()
            for flag in ("assume-unchanged", "skip-worktree"):
                with self.subTest(flag=flag):
                    git(root, "update-index", f"--{flag}", "--", ".gitignore")
                    tracked = root / ".gitignore"
                    original = tracked.read_bytes()
                    tracked.write_bytes(original + b"# changed bytes\n")
                    self.assertEqual(git(root, "status", "--porcelain=v1"), "")
                    with self.assertRaisesRegex(ValueError, "assume-unchanged or skip-worktree"):
                        verify_inputs(root, head, {"target/"})
                    tracked.write_bytes(original)
                    git(root, "update-index", f"--no-{flag}", "--", ".gitignore")


if __name__ == "__main__":
    unittest.main()
