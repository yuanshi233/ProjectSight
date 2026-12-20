"""Negative architecture check using a captured real workspace graph."""

import json
import subprocess
import unittest

from check_arch import violations


class ArchitectureTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.metadata = subprocess.check_output(["cargo", "metadata", "--locked", "--format-version", "1"])

    def test_resolved_workspace(self):
        self.assertEqual(violations(json.loads(self.metadata)), [])

    def test_rejects_reverse_edge_and_transitive_tauri(self):
        graph = json.loads(self.metadata)
        ids = {package["name"]: package["id"] for package in graph["packages"]}
        nodes = {node["id"]: node for node in graph["resolve"]["nodes"]}
        nodes[ids["projectsight-core"]]["dependencies"].append(ids["projectsight-desktop"])
        errors = violations(graph)
        for assertion in ("projectsight-core: workspace edges", "projectsight-cli: headless dependency reaches tauri"):
            self.assertTrue(any(error.startswith(assertion) for error in errors), errors)


if __name__ == "__main__":
    unittest.main()
