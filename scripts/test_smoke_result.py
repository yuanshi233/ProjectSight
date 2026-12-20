import unittest

from smoke_result import SMOKE, reject_reasons


class SummaryTests(unittest.TestCase):
    def test_complete_is_accepted(self):
        self.assertEqual(reject_reasons(SMOKE, [(key, "success") for key in SMOKE]), [])

    def test_does_not_promote_incomplete_or_unsuccessful_results(self):
        states = [(key, "success") for key in SMOKE if key != "desktop"]
        self.assertIn("missing: desktop", reject_reasons(SMOKE, states))
        for status in ("failure", "cancelled", "skipped", ""):
            with self.subTest(status=status):
                self.assertTrue(reject_reasons(SMOKE, states + [("desktop", status)]))
        self.assertIn("duplicate: docs", reject_reasons(SMOKE, states + [("docs", "success")]))


if __name__ == "__main__":
    unittest.main()
