"""Real Git/Gitleaks regression for a secret introduced only in a merge tree."""

from pathlib import Path
import secrets
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

SCRIPT = Path(__file__).with_name("check_secrets.py").resolve()


class MergeRangeTests(unittest.TestCase):
    def test_rejects_content_missing_from_default_git_log_patches(self):
        with TemporaryDirectory(prefix="projectsight-secret-range-") as root:
            def git(*args):
                command = ["git", "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", *args]
                return subprocess.check_output(command, cwd=root, text=True).strip()

            git("init", "-q")
            tree = git("write-tree")
            base = git("commit-tree", tree, "-m", "base")
            left = git("commit-tree", tree, "-p", base, "-m", "left")
            right = git("commit-tree", tree, "-p", base, "-m", "right")
            marker = "".join(("gh", "p_", secrets.token_hex(18)))
            (Path(root) / "fixture.txt").write_text(f'token = "{marker}"\n', encoding="utf-8")
            git("add", "fixture.txt")
            merge = git("commit-tree", git("write-tree"), "-p", left, "-p", right, "-m", "merge")
            history = subprocess.run([
                "gitleaks", "--no-banner", "--redact=100", "--exit-code=19", "git",
                f"--log-opts={base}..{merge}", ".",
            ], cwd=root, capture_output=True, check=False)
            self.assertEqual(history.returncode, 0, history.stderr)
            clean_tip = git("commit-tree", tree, "-p", merge, "-m", "remove merge-only fixture")
            self.assertEqual(git("diff", base, clean_tip), "")
            for tip in (merge, clean_tip):
                with self.subTest(tip=tip):
                    scan = subprocess.run([sys.executable, str(SCRIPT), base, tip], cwd=root,
                                          capture_output=True, check=False)
                    self.assertEqual(scan.returncode, 19, scan.stderr)
                    self.assertNotIn(marker.encode(), scan.stdout + scan.stderr)


if __name__ == "__main__":
    unittest.main()
