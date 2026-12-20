import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from validate_docs import Document, tracked_paths

ROOT = Path(__file__).resolve().parents[1]


def git(root, *args):
    subprocess.run(['git', *args], cwd=root, check=True, capture_output=True)


class DocumentTests(unittest.TestCase):
    def test_fences_hide_examples_and_require_matching_closer(self):
        errors = []
        doc = Document(
            '# Example\n````text\n```\n[ignored](missing.md)\n~~~~\n````\n'
            '~~~\n````\n[also ignored](missing.md)\n',
            lambda line, error: errors.append((line, error)),
        )
        self.assertFalse(doc.links)
        self.assertEqual(errors, [(7, 'unclosed Markdown fence')])

    def test_closed_html_comments_hide_links_and_resume_parsing(self):
        errors = []
        doc = Document(
            '# Example\n<!-- [hidden](missing.md) -->\n'
            '<!--\n[also hidden](missing.md)\n'
            '--><!-- [adjacent](missing.md) -->[visible](present.md)\n'
            '`<!--` and [inline example](present.md)\n'
            '```md\n<!--\n```\n[after fence](present.md)\n',
            lambda line, error: errors.append((line, error)),
        )
        self.assertEqual(errors, [])
        self.assertEqual(doc.links, [(5, 'present.md'), (6, 'present.md'), (10, 'present.md')])

    def test_literal_html_comment_markers_do_not_hide_links(self):
        examples = (
            r'Example: \<!-- [visible](present.md)',
            '[visible](present.md "<!-- example")',
            '[reference]: present.md "<!-- example"',
        )
        for example in examples:
            with self.subTest(example=example):
                errors = []
                doc = Document(
                    f'# Example\n{example}\n[next](missing.md)\n',
                    lambda line, error: errors.append((line, error)),
                )
                self.assertEqual(errors, [])
                self.assertEqual(doc.links, [(2, 'present.md'), (3, 'missing.md')])

        for example in (r'\\<!-- [hidden](missing.md)', 'text ](present.md "<!-- example")'):
            with self.subTest(example=example):
                errors = []
                Document(example, lambda line, error: errors.append((line, error)))
                self.assertEqual(errors, [(1, 'unclosed HTML comment')])

    def test_unicode_and_duplicate_heading_anchors(self):
        doc = Document('# 文件 Access\n## 同名\n## 同名\n<a id="custom"></a>\n', lambda line, error: self.fail(f'{line}: {error}'))
        self.assertEqual(doc.anchors, {'文件-access', '同名', '同名-1', 'custom'})


class ValidatorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.temp.cleanup)
        cls.root = Path(cls.temp.name).resolve()
        git(cls.root, 'init', '-q')
        for path in tracked_paths(ROOT):
            source = ROOT / path
            if source.resolve() != source or not source.is_file():
                continue
            dest = cls.root / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            if path.lower().endswith('.md') or path == 'scripts/validate_docs.py':
                shutil.copyfile(source, dest)
            else:
                # Only file existence matters for non-Markdown link targets.
                dest.touch()
        (cls.root / 'docs/_validator_fixture_asset.txt').touch()
        git(cls.root, 'add', '--all')

    def run_validator(self):
        return subprocess.run(
            [sys.executable, '-X', 'utf8', '-B', 'scripts/validate_docs.py'],
            cwd=self.root, capture_output=True, encoding='utf-8', check=False,
        )

    def mutate(self, path, transform):
        file = self.root / path
        original = file.read_bytes()
        self.addCleanup(file.write_bytes, original)
        changed = transform(original)
        self.assertNotEqual(original, changed)
        file.write_bytes(changed)

    def replace(self, path, old, new):
        self.mutate(path, lambda data: data.replace(old.encode(), new.encode(), 1))

    def expect_error(self, *diagnostics):
        result = self.run_validator()
        self.assertEqual(result.returncode, 1, result.stderr)
        for diagnostic in diagnostics:
            with self.subTest(diagnostic=diagnostic):
                self.assertIn(diagnostic, result.stderr)

    def test_baseline_passes(self):
        result = self.run_validator()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('local links and T01–T12 structure', result.stdout)

    def test_versioned_non_markdown_asset_is_a_valid_link_target(self):
        self.mutate('README.md', lambda data: data + b'\n[asset](docs/_validator_fixture_asset.txt)\n')
        result = self.run_validator()
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_validator_does_not_read_redirected_markdown(self):
        path = self.root / 'docs/CHANGELOG.md'
        original = path.read_bytes()
        with tempfile.TemporaryDirectory() as outside:
            external = Path(outside) / 'external.md'
            external.write_bytes(b'\xff')
            path.unlink()
            try:
                try:
                    path.symlink_to(external)
                except OSError as exc:
                    self.skipTest(f'host cannot create a file symlink: {exc}')
                result = self.run_validator()
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertIn('docs/CHANGELOG.md:1: symlink, junction or other redirect', result.stderr)
                self.assertNotIn('invalid UTF-8', result.stderr)
            finally:
                path.unlink(missing_ok=True)
                path.write_bytes(original)

    def test_invalid_utf8_and_unclosed_fence_fail(self):
        self.mutate('docs/CHANGELOG.md', lambda data: data + b'\xff')
        self.mutate('docs/ARCHITECTURE.md', lambda data: data + b'\n```text\n')
        result = self.run_validator()
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertRegex(result.stderr, r'docs/CHANGELOG\.md:\d+: invalid UTF-8')
        self.assertRegex(result.stderr, r'docs/ARCHITECTURE\.md:\d+: unclosed Markdown fence')

    def test_unclosed_html_comment_fails_at_the_opening_line(self):
        path = 'README.md'
        original = (self.root / path).read_bytes()
        self.mutate(path, lambda data: data + (
            b'\n<!-- closed first -->\n<!--\n\n[hidden link](docs/not-exist.md)\n'
        ))
        result = self.run_validator()
        self.assertEqual(result.returncode, 1, result.stderr)
        opening_line = original.count(b'\n') + 3
        self.assertIn(f'{path}:{opening_line}: unclosed HTML comment', result.stderr)
        self.assertNotIn('docs/not-exist.md', result.stderr)

    def test_local_target_and_anchor_fail(self):
        self.mutate('README.md', lambda data: data + (
            '\n[case](docs/roadmap.md)\n[anchor](docs/QUALITY_GATES.md#no-such-section)\n'
            '[escape](../out.md)\n[reference]: docs/missing.md\n'
        ).encode())
        self.expect_error('target is missing or untracked: docs/roadmap.md',
                          'local Markdown anchor not found: docs/QUALITY_GATES.md#no-such-section',
                          'link leaves the repository: ../out.md',
                          'target is missing or untracked: docs/missing.md')

    def test_nested_parentheses_in_inline_and_reference_links_are_checked(self):
        self.mutate('README.md', lambda data: data + (
            '\n[nested](docs/missing(one(two)).md "title")\n'
            '[nested-reference]: docs/missing(three(four)).md\n'
        ).encode())
        self.expect_error('local link target is missing or untracked: docs/missing(one(two)).md',
                          'local link target is missing or untracked: docs/missing(three(four)).md')

    def test_t06_predecessor_direction_cannot_be_reversed(self):
        self.replace('docs/ROADMAP.md', 'T05 后跨端验收', 'T05 前跨端验收')
        self.replace('docs/tasks/T06-desktop-workflow.md', 'T04 后接真实事实', 'T04 前接真实事实')
        self.expect_error(
            'docs/ROADMAP.md:16: T06 phases must remain',
            'docs/tasks/T06-desktop-workflow.md:29: T06 phases must remain',
        )

    def test_required_metadata_and_key_structure_fail(self):
        self.replace('README.md', '**Scope:**', '**Not Scope:**')
        self.replace('docs/QUALITY_GATES.md', '| DOCS |', '| SKIP-DOCS |')
        self.replace('docs/SECURITY_MODEL.md', '### 文件访问观测证据', '### 其他证据')
        self.expect_error('metadata field: 范围 / Scope', 'expected one DOCS gate row',
                          'expected one required section: 文件访问观测证据')

    def test_task_id_and_missing_task_section_fail(self):
        self.replace('docs/tasks/T01-engineering-bootstrap.md', '# T01 ·', '# T00 ·')
        self.replace('docs/tasks/T04-rules-and-json-report.md', '## 15 测试计划', '### 15 测试计划')
        self.expect_error('H1 task ID must match T01', 'expected exactly the prescribed H2 sections 01–20')

    def test_roadmap_and_card_dependency_drift_fail(self):
        self.replace('docs/ROADMAP.md', '| T05 和 T06 |', '| T05 |')
        self.replace('docs/tasks/T03-scanning-and-exact-duplicates.md', '直接前置：T02', '直接前置：T01')
        self.replace('docs/tasks/T06-desktop-workflow.md', 'T04 后接真实事实', 'T04 后跨端验收')
        self.expect_error('T07 roadmap dependencies differ', '§06 direct dependencies must be T02',
                          'T06 phases must remain T02 shell / T04 real data / T05 cross-client acceptance')


if __name__ == '__main__':
    unittest.main()
