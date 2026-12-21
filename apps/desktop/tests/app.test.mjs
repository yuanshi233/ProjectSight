import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { App } from '../.tmp/unit/App.js';
import { DiffView } from '../.tmp/unit/DiffView.js';
import { DuplicateView } from '../.tmp/unit/DuplicateView.js';
import { ReportView } from '../.tmp/unit/ReportView.js';
import { previewError } from '../.tmp/unit/preview.js';

test('requires project selection before scanning', () => {
  const html = renderToStaticMarkup(createElement(App));
  assert.ok(html.includes('<h1>ProjectSight</h1>'));
  assert.ok(html.includes('尚未选择目录'));
  assert.ok(html.includes('<button>选择项目目录</button>'));
  assert.ok(html.includes('disabled="">开始扫描</button>'));
  assert.ok(html.includes('disabled="">分析重复文件</button>'));
  assert.ok(html.includes('disabled="">报告对比</button>'));
  assert.ok(!html.includes('导出 JSON'));
});

test('renders incomplete results and escapes project-controlled text', () => {
  const report = {
    summary: { complete: false, files: 1, directories: 1, bytes: 143, physical_lines: 1,
      text_files: 1, binary_files: 0, unreadable_files: 0, skipped_entries: 0, findings: 1, errors: 1 },
    extensions: [{ extension: 'rs', files: 1, bytes: 143 }],
    findings: [{ path: '<sample>.rs', line: 1, severity: 'warning', rule_id: 'long_line',
      message: '<sample text>', measured_length: 141 }],
    errors: [{ code: 'scan_limit', path: '.', message: 'Stopped at limit' }],
    limitations: [],
  };
  const result = renderToStaticMarkup(createElement(ReportView, { report }));
  assert.ok(result.includes('结果不完整'));
  assert.ok(result.includes('&lt;sample&gt;.rs:1'));
  assert.ok(result.includes('&lt;sample text&gt;'));
  assert.ok(result.includes('143 B'));
  assert.ok(!result.includes('<sample text>'));
});

test('preserves structured cancellation and hides unstructured IPC details', () => {
  const cancellation = { code: 'scan_cancelled', message: '扫描已取消。' };
  assert.deepEqual(previewError(cancellation), cancellation);
  assert.equal(previewError('native details').code, 'ipc_unavailable');
  assert.ok(!previewError(new Error('native details')).message.includes('native details'));
});

test('renders comparable history changes without relying on line numbers', () => {
  const finding = (line, severity = 'warning') => ({
    rule_id: 'quality.line-length', severity, path: 'src/main.rs', line,
    measured_length: 140, message: 'line exceeds 120 Unicode scalar values',
  });
  const diff = {
    comparable: true,
    incomparable_reasons: [],
    added: [finding(8)],
    persistent: [{ previous: finding(2), current: finding(5) }],
    resolved: [finding(9)],
    severity_changed: [{ previous: finding(4, 'warning'), current: finding(4, 'high') }],
    counts: { added: 1, persistent: 1, resolved: 1, severity_changed: 1 },
  };
  const html = renderToStaticMarkup(createElement(DiffView, { diff }));
  assert.ok(html.includes('新增问题'));
  assert.ok(html.includes('已解决问题'));
  assert.ok(html.includes('严重程度变化'));
  assert.ok(html.includes('warning → high'));
  assert.ok(html.includes('src/main.rs:5'));
});

test('renders incomparable reports without claiming resolution', () => {
  const diff = {
    comparable: false,
    incomparable_reasons: [{ code: 'previous_incomplete' },
      { code: 'coverage_changed', previous_skipped: 1, current_skipped: 4,
        previous_unreadable: 0, current_unreadable: 1 }],
    added: [], persistent: [], resolved: [], severity_changed: [],
    counts: { added: 0, persistent: 0, resolved: 0, severity_changed: 0 },
  };
  const html = renderToStaticMarkup(createElement(DiffView, { diff }));
  assert.ok(html.includes('当前两份报告不可比较'));
  assert.ok(html.includes('缺失问题不能视为已解决'));
  assert.ok(!html.includes('已解决问题'));
});

test('renders verified duplicate groups without offering deletion', () => {
  const report = {
    mode: 'analyze-preview',
    summary: { complete: true, files: 3, directories: 1, bytes: 14, physical_lines: 1,
      text_files: 3, binary_files: 0, unreadable_files: 0, skipped_entries: 0, findings: 0, errors: 0 },
    extensions: [], findings: [], errors: [], limitations: [],
    duplicates: [{
      size: 4, sha256: Array(32).fill(255), members: ['a.txt', 'b.txt'], duplicate_logical_bytes: 4,
    }],
  };
  const html = renderToStaticMarkup(createElement(DuplicateView, { report }));
  assert.ok(html.includes('精确重复分组'));
  assert.ok(html.includes('a.txt'));
  assert.ok(html.includes('b.txt'));
  assert.ok(html.includes('逻辑重复体积'));
  assert.ok(html.includes('不会自动删除文件'));
  assert.ok(!html.includes('删除所选'));
});

test('bounds duplicate group and member rendering', () => {
  const groups = Array.from({ length: 60 }, (_, group) => ({
    size: 0,
    sha256: Array(32).fill(0),
    members: Array.from({ length: 60 }, (_, member) => `group-${group}/member-${member}.txt`),
    duplicate_logical_bytes: 0,
  }));
  const report = {
    mode: 'analyze-preview',
    summary: { complete: true, files: 3600, directories: 61, bytes: 0, physical_lines: 0,
      text_files: 3600, binary_files: 0, unreadable_files: 0, skipped_entries: 0, findings: 0, errors: 0 },
    extensions: [], findings: [], errors: [], limitations: [], duplicates: groups,
  };
  const html = renderToStaticMarkup(createElement(DuplicateView, { report }));
  assert.ok(html.includes('1–25 / 60 组'));
  assert.ok(html.includes('group-0/member-0.txt'));
  assert.ok(html.includes('该组另有 10 个成员未展开'));
  assert.ok(!html.includes('group-25/member-0.txt'));
});
