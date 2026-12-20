import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { App } from '../.tmp/unit/App.js';

const html = renderToStaticMarkup(createElement(App));

test('renders a named, explicitly non-product T01 window', () => {
  assert.match(html, /<main><h1>ProjectSight<\/h1>/u);
  assert.match(html, /T01 桌面工程骨架（非产品版本）/u);
  assert.match(html, /不扫描项目、不读取项目文件、不发送数据/u);
});

test('offers no controls or links for unimplemented workflows', () => {
  assert.doesNotMatch(html, /<(?:a|button|form|input|select|textarea)\b|\brole="button"/iu);
});
