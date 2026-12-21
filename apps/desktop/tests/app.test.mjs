import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { App } from '../.tmp/unit/App.js';
import { ReportView } from '../.tmp/unit/ReportView.js';
import { previewError } from '../.tmp/unit/preview.js';

test('requires project selection before scanning', () => {
  const html = renderToStaticMarkup(createElement(App));
  assert.ok(html.includes('<h1>ProjectSight</h1>'));
  assert.ok(html.includes('尚未选择目录'));
  assert.ok(html.includes('<button>选择项目目录</button>'));
  assert.ok(html.includes('disabled="">开始扫描</button>'));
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
