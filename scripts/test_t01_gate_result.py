"""The formal aggregation logic must never turn insufficient evidence green."""

import hashlib
import json
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from t01_gate_result import assert_raw_result, verify


class T01SummaryTests(unittest.TestCase):
    def test_rejects_zero_tests_and_unsupported_snapshot_cli(self):
        with self.assertRaisesRegex(ValueError, "no successful Rust tests"):
            assert_raw_result("RUST-TEST.unit", b"test result: ok. 0 passed; 0 failed\n", {})
        with self.assertRaisesRegex(ValueError, "contains skips"):
            assert_raw_result("DOCS.regression", b"Ran 15 tests in 1s\nOK (skipped=1)\n", {})
        with self.assertRaisesRegex(ValueError, "missing build artifact"):
            assert_raw_result("RUST-BUILD.headless", b"Finished build\n", {})
        result = subprocess.run([sys.executable, str(Path(__file__).with_name("t01_gate_result.py")),
                                 "snapshot:" + "0" * 64, "index.json"], capture_output=True)
        self.assertEqual(result.returncode, 2)
        self.assertIn(b"non-Git snapshots require independent verification", result.stderr)

    def test_rejects_failed_missing_cancelled_and_unbound_results(self):
        version = "git:" + "1" * 40
        manifest = Path(__file__).with_name("t01_gate_instances.json")
        instances = json.loads(manifest.read_text(encoding="utf-8"))
        output = b"synthetic summary regression fixture, not an executed product check\n"
        with TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            entries = []
            for item in instances:
                header = dict(item, version=version, status="PASS", exit_code=0)
                content = json.dumps(header).encode() + b"\n" + output
                name = f"{item['id']}.log"
                (root / name).write_bytes(content)
                entries.append(dict(header, log=name, sha256=hashlib.sha256(content).hexdigest()))
            self.assertEqual(verify(version, instances, entries, root), [])
            missing = [item for item in entries if item["id"] != "WEB-LINT.typescript"]
            self.assertIn("WEB-LINT.typescript: missing result", verify(version, instances, missing, root))
            for edit in ({"status": "FAIL", "exit_code": 1}, {"status": "CANCELLED", "exit_code": None},
                         {"status": "NOT TESTED"}, {"exit_code": False}, {"log": "../out.log"},
                         {"sha256": "bad"}, {"version": "git:" + "2" * 40}, {"environment": "windows-test"}):
                with self.subTest(edit=edit):
                    self.assertTrue(verify(version, instances, entries[:-1] + [entries[-1] | edit], root))
            reused = entries[-1] | {key: entries[0][key] for key in ("log", "sha256")}
            self.assertIn("raw log reused", "\n".join(verify(version, instances, entries[:-1] + [reused], root)))
            # Using a legitimate hash for a different instance still fails with a copied file.
            copy = root / "copied.log"
            copy.write_bytes((root / entries[0]["log"]).read_bytes())
            self.assertIn("raw-log identity", "\n".join(verify(version, instances,
                          entries[:-1] + [reused | {"log": copy.name}], root)))
            path = root / entries[-1]["log"]
            corrupt = path.read_bytes().replace(b'"exit_code": 0', b'"exit_code": false', 1)
            path.write_bytes(corrupt)
            updated = entries[-1] | {"sha256": hashlib.sha256(corrupt).hexdigest()}
            self.assertIn("raw-log identity", "\n".join(verify(version, instances, entries[:-1] + [updated], root)))


if __name__ == "__main__":
    unittest.main()
