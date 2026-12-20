"""Validate the repository's versioned Markdown using only Python and Git."""

import posixpath
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path, PurePosixPath
from urllib.parse import unquote, urlsplit

METADATA = (('用途', 'Purpose'), ('范围', 'Scope'), ('状态', 'Status'),
            ('相关文档', 'Related'), ('同步更新', 'Update with'))
TASK_IDS = tuple(f'T{n:02}' for n in range(1, 13))
# The current approved direct dependencies; T03 separately cites inherited T01 evidence.
DEPENDENCIES = dict(zip(TASK_IDS, (
    (), ('T01',), ('T02',), ('T03',), ('T04',), ('T02', 'T04', 'T05'),
    ('T05', 'T06'), ('T07',), ('T08',), ('T09',), ('T10',), ('T11',),
)))
TASK_SECTIONS = (
    '任务编号和名称', '任务目标', '背景', '任务范围', '明确的非目标', '前置依赖',
    '输入', '输出', '影响模块', '详细实施步骤', '接口与数据契约', '错误处理',
    '安全要求', '性能要求', '测试计划', '验收标准', '验收证据', '失败条件',
    '完成后同步', '后续衔接',
)
KEY_SECTIONS = {
    'AGENTS.md': (), 'README.md': (), 'README.zh-CN.md': (), 'SECURITY.md': (),
    'docs/README.md': (), 'docs/AGENT_HANDOFF.md': ('首读顺序', '启动 T01'),
    'docs/ROADMAP.md': (),
    'docs/QUALITY_GATES.md': ('T01 GATE-01 必跑矩阵', '本地执行与远端证据'),
    'docs/DEFINITION_OF_DONE.md': ('状态与签收',),
    'docs/ENGINEERING_STANDARDS.md': ('文档状态',),
    'docs/DEPENDENCY_POLICY.md': (),
    'docs/SECURITY_MODEL.md': ('原生文件系统验证矩阵', '文件访问观测证据'),
    'docs/DOCUMENTATION_REVIEW.md': ('实施契约待决事项', '后续阶段证据判据'),
    'docs/RELEASE_PROCESS.md': ('T07 内部预览流程', 'T12 正式发行流程'),
}
HEADING = re.compile(r'^ {0,3}(#{1,6})[ \t]+(.+?)(?:[ \t]+#+)?[ \t]*$')
FENCE = re.compile(r'^ {0,3}(`{3,}|~{3,})(.*)$')
META = re.compile(r'^- \*\*([^:*]+):\*\*\s*(.+\S|\S)\s*$')
TASK_ID = re.compile(r'\bT[0-9]{2}(?![0-9])', re.ASCII)
CODE = re.compile(r'(?<!`)(`+)(?!`)(.*?)(?<!`)\1(?!`)')
LINK_START = re.compile(r'(?<!\\)\]\(\s*')
LINK_TITLE = r'''(?:[ \t]+(?:"[^"]*"|'[^']*'|\([^()]*\)))?'''
LINK_END = re.compile(LINK_TITLE + r'\s*\)')
REFERENCE_START = re.compile(r'^ {0,3}\[[^\]]+\]:\s*')
REFERENCE_END = re.compile(LINK_TITLE + r'[ \t]*$')
COMMENT_TOKEN = re.compile(r'<!--|\\[\\<`\[\]]|' + CODE.pattern + '|' + LINK_START.pattern + r'|\[|\]')
ANGLE_DESTINATION = re.compile(r'<([^<>\n]*)>')
ESCAPED_PAREN = re.compile(r'\\([()])')
ANCHOR = re.compile(r'''<a\b[^>]*?\s(?:name|id)=["']([^"']+)["']''', re.I)
ROADMAP_ROW = re.compile(r'^\| \[(T[0-9]{2})\]\(([^()]+)\) \| [^|]+ \| ([^|]+) \|$')


def markdown_lines(text, error):
    """Return numbered prose lines, excluding block fences and HTML comments."""
    fence = None
    comment_line = None
    prose = []
    for line_no, line in enumerate(text.splitlines(), 1):
        match = FENCE.match(line)
        if fence:
            if match and match[1][0] == fence[0][0] and len(match[1]) >= len(fence[0]) and not match[2].strip():
                fence = None
            continue
        if comment_line is None and match and (match[1][0] == '~' or '`' not in match[2]):
            fence = (match[1], line_no)
            continue
        visible = ''
        while line:
            if comment_line is not None:
                _, marker, line = line.partition('-->')
                if not marker:
                    break
                comment_line = None
                continue
            opening = comment_opening(line)
            if opening is None:
                visible += line
                break
            visible += line[:opening.start()]
            comment_line = line_no
            line = line[opening.end():]
        prose.append((line_no, visible))
    if fence:
        error(fence[1], 'unclosed Markdown fence')
    if comment_line is not None:
        error(comment_line, 'unclosed HTML comment')
    return prose


def slug(title):
    plain = CODE.sub(r'\2', title)
    return ''.join(c for c in plain.lower().replace(' ', '-') if c.isalnum() or c in '_-')


def link_destination(text, start):
    """Read a single-line angle or balanced bare link destination."""
    if text.startswith('<', start):
        match = ANGLE_DESTINATION.match(text, start)
        return (match[1], match.end()) if match else None
    end, nesting = start, 0
    while end < len(text):
        char = text[end]
        if char.isspace() or char in '<>':
            break
        if char == '\\' and end + 1 < len(text) and text[end + 1] in '()':
            end += 2
            continue
        if char == '(':
            nesting += 1
        elif char == ')':
            if not nesting:
                break
            nesting -= 1
        end += 1
    if nesting:
        return None
    return ESCAPED_PAREN.sub(r'\1', text[start:end]), end


def comment_opening(line):
    """Find a comment outside inline code, escapes and supported link syntax."""
    if '<!--' not in line:
        return None
    definition = REFERENCE_START.match(line)
    if definition and (link := link_destination(line, definition.end())):
        if REFERENCE_END.match(line, link[1]):
            return None
    end, brackets = 0, 0
    while token := COMMENT_TOKEN.search(line, end):
        if token[0] == '<!--':
            return token
        end = token.end()
        if token[0] == '[':
            brackets += 1
        elif token[0].startswith(']') and brackets:
            brackets -= 1
            if token[0] != ']' and (link := link_destination(line, end)):
                if close := LINK_END.match(line, link[1]):
                    end = close.end()
    return None


class Document:
    def __init__(self, text, error):
        self.lines = markdown_lines(text, error)
        self.headings = [(n, len(m[1]), m[2]) for n, s in self.lines if (m := HEADING.match(s))]
        self.anchors = set()
        self.links = []
        for _, _, title in self.headings:
            base = anchor = slug(title)
            suffix = 1
            while anchor in self.anchors:
                anchor = f'{base}-{suffix}'
                suffix += 1
            self.anchors.add(anchor)
        for n, line in self.lines:
            visible = CODE.sub('', line)
            self.anchors.update(ANCHOR.findall(visible))
            definition = REFERENCE_START.match(visible)
            if definition and (link := link_destination(visible, definition.end())):
                self.links.append((n, link[0]))
            for match in LINK_START.finditer(visible):
                link = link_destination(visible, match.end())
                if link and LINK_END.match(visible, link[1]):
                    self.links.append((n, link[0]))

    def check_structure(self, error):
        title = [h for h in self.headings if h[1] == 1]
        first = next((n for n, text in self.lines if text.strip()), 1)
        if len(title) != 1 or title[0][0] != first:
            error(first, 'expected exactly one H1 at the start')
        header = []
        for n, text in self.lines:
            if n <= first:
                continue
            if match := META.match(text):
                header.append(match[1])
            elif text.strip():
                break
        for field in METADATA:
            if sum(header.count(name) for name in field) != 1:
                error(first, f'expected one non-empty metadata field: {field[0]} / {field[1]}')
        level = 1
        for n, depth, _ in self.headings:
            if depth > level + 1:
                error(n, f'heading level jumps from H{level} to H{depth}')
            level = depth


def task_sequence(text):
    return tuple(dict.fromkeys(TASK_ID.findall(text)))


def check_task(doc, task_id, error):
    sections = [(n, title) for n, level, title in doc.headings if level == 2]
    wanted = [f'{i:02} {title}' for i, title in enumerate(TASK_SECTIONS, 1)]
    if [title for _, title in sections] != wanted:
        error(1, 'expected exactly the prescribed H2 sections 01–20 in order')
        return
    title = next((title for _, level, title in doc.headings if level == 1), '')
    if not title.startswith(f'{task_id} · '):
        error(1, f'H1 task ID must match {task_id}')
    body = [' '.join(text.strip() for n, text in doc.lines if start < n < end).strip()
            for (start, _), (end, _) in zip(sections, sections[1:] + [(float('inf'), '')])]
    for i, text in enumerate(body):
        if not text:
            error(sections[i][0], f'empty task section {wanted[i]}')
    if task_sequence(body[0]) != (task_id,):
        error(sections[0][0], f'§01 must identify {task_id}')
    expected = DEPENDENCIES[task_id]
    dependencies = body[5].split('。', 1)[0]
    allowed = set(expected) | {task_id} | ({'T01'} if task_id == 'T03' else set())
    if task_sequence(dependencies) != expected or set(task_sequence(body[5])) - allowed:
        error(sections[5][0], f'§06 direct dependencies must be {", ".join(expected) or "none"}')
    if task_id == 'T06':
        check_t06_phases(dependencies, sections[5][0], error)


def check_t06_phases(text, line, error):
    phrases = text.split('；')
    # These are the roadmap and task-card phrasings of the same approved ordering.
    expected = (
        r'T02\s+后(?:可)?搭壳(?:和IPC)?',
        r'T04\s+后接真实(?:数据|事实)',
        r'T05\s+(?:通过)?后(?:完成)?跨端验收',
    )
    if len(phrases) != len(expected) or any(
        not re.fullmatch(pattern, phrase.strip()) for pattern, phrase in zip(expected, phrases)
    ):
        error(line, 'T06 phases must remain T02 shell / T04 real data / T05 cross-client acceptance')


def check_roadmap(doc, cards, error):
    order = []
    for n, text in doc.lines:
        if not text.startswith('| ['):
            continue
        match = ROADMAP_ROW.fullmatch(text)
        if not match:
            error(n, 'malformed roadmap task row')
            continue
        task_id, destination, prerequisites = match.groups()
        order.append(task_id)
        if cards.get(task_id) != f'docs/{destination}':
            error(n, f'{task_id} roadmap link must match its task card')
        if task_sequence(prerequisites) != DEPENDENCIES.get(task_id):
            error(n, f'{task_id} roadmap dependencies differ from the approved task graph')
        if task_id == 'T06':
            check_t06_phases(prerequisites, n, error)
    if tuple(order) != TASK_IDS:
        error(1, 'roadmap must list T01–T12 once each and in order')


def local_link(path, target):
    parsed = urlsplit(target)
    if parsed.scheme or parsed.netloc:
        return None
    relative = unquote(parsed.path, errors='strict')
    if relative.startswith('/') or '\\' in relative or '\x00' in relative:
        raise ValueError(f'expected a repository-relative path: {target}')
    resolved = posixpath.normpath(posixpath.join(posixpath.dirname(path), relative)) if relative else path
    if resolved == '..' or resolved.startswith('../'):
        raise ValueError(f'link leaves the repository: {target}')
    return resolved, unquote(parsed.fragment, errors='strict')


def tracked_paths(root):
    output = subprocess.check_output(['git', 'ls-files', '--cached', '-z'], cwd=root)
    return set(output.decode('utf-8').split('\0')) - {''}


def validate(root):
    tracked = tracked_paths(root)
    directories = {parent.as_posix() for path in tracked for parent in PurePosixPath(path).parents}
    documents = {}
    errors = []

    def report(path):
        return lambda n, message: errors.append(f'{path}:{n}: {message}')

    def worktree_path(path):
        file = root / path
        if file.resolve() != file:
            raise ValueError('symlink, junction or other redirect is not a checked repository path')
        return file

    for path in sorted(p for p in tracked if p.lower().endswith('.md')):
        error = report(path)
        try:
            file = worktree_path(path)
            if not file.is_file():
                raise ValueError('versioned Markdown is not a regular file')
            data = file.read_bytes()
            documents[path] = Document(data.decode('utf-8-sig'), error)
        except UnicodeDecodeError as exc:
            error(data[:exc.start].count(b'\n') + 1, 'invalid UTF-8')
        except (OSError, RuntimeError, ValueError) as exc:
            error(1, str(exc))
    gates = documents.get('docs/QUALITY_GATES.md')
    if gates and sum(text.startswith('| DOCS |') for _, text in gates.lines) != 1:
        report('docs/QUALITY_GATES.md')(1, 'expected one DOCS gate row')
    for path, sections in KEY_SECTIONS.items():
        if path not in documents:
            report(path)(1, 'required document is missing or unreadable')
        else:
            headings = Counter(title for _, _, title in documents[path].headings)
            for title in sections:
                if headings[title] != 1:
                    report(path)(1, f'expected one required section: {title}')
    cards = {}
    links = 0
    for path, doc in documents.items():
        error = report(path)
        doc.check_structure(error)
        if path.startswith('docs/tasks/'):
            match = re.fullmatch(r'docs/tasks/(T[0-9]{2})-[a-z0-9-]+\.md', path)
            if not match or match[1] not in TASK_IDS or match[1] in cards:
                error(1, 'invalid or duplicate task card filename')
            else:
                cards[match[1]] = path
                check_task(doc, match[1], error)
        for n, target in doc.links:
            try:
                link = local_link(path, target)
                if link is None:
                    continue
                links += 1
                name, anchor = link
                file = worktree_path(name)
                if not ((name in tracked and file.is_file()) or (name in directories and file.is_dir())):
                    error(n, f'local link target is missing or untracked: {target}')
                elif anchor and (name not in documents or anchor not in documents[name].anchors):
                    error(n, f'local Markdown anchor not found: {target}')
            except (OSError, RuntimeError, ValueError) as exc:
                error(n, str(exc))
    for task_id in sorted(set(TASK_IDS) - cards.keys()):
        report('docs/tasks')(1, f'missing task card {task_id}')
    if 'docs/ROADMAP.md' in documents:
        check_roadmap(documents['docs/ROADMAP.md'], cards, report('docs/ROADMAP.md'))
    return errors, len(documents), links


def main():
    root = Path(__file__).resolve().parents[1]
    try:
        errors, files, links = validate(root)
    except (OSError, UnicodeError, subprocess.CalledProcessError) as exc:
        print(f'Cannot enumerate repository files: {exc}', file=sys.stderr)
        return 2
    if errors:
        print('\n'.join(errors), file=sys.stderr)
        return 1
    print(f'Checked {files} versioned Markdown files, {links} local links and T01–T12 structure.')
    return 0


if __name__ == '__main__':
    sys.exit(main())
