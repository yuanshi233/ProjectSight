import { useState } from 'react';
import { count, size, type DuplicateGroup, type Report } from './preview.js';

const groupPageSize = 25;
const memberPreviewLimit = 50;

function digestPrefix(group: DuplicateGroup) {
  return group.sha256.slice(0, 8).map((byte) => byte.toString(16).padStart(2, '0')).join('') + '…';
}

export function DuplicateView({ report }: { report: Report }) {
  const [page, setPage] = useState(0);
  const groups = report.duplicates ?? [];
  const logicalBytes = groups.reduce((total, group) => total + group.duplicate_logical_bytes, 0);
  if (groups.length === 0) {
    return <section className='panel'>
      <h3>精确重复文件</h3>
      <p>{report.mode === 'analyze-preview'
        ? '本次分析没有发现字节完全相同的文本文件。'
        : '这份报告尚未运行精确重复文件分析。请返回扫描工作台，在已选择项目上运行重复分析。'}</p>
      <p className='muted'>重复分析只读取并核验文件，不会删除或移动用户文件。</p>
    </section>;
  }
  const start = page * groupPageSize;
  const visibleGroups = groups.slice(start, start + groupPageSize);

  return <>
    <dl className='metrics'>
      <div><dt>重复组</dt><dd>{count(groups.length)}</dd></div>
      <div><dt>涉及文件</dt><dd>{count(groups.reduce((total, group) => total + group.members.length, 0))}</dd></div>
      <div><dt>逻辑重复体积</dt><dd>{size(logicalBytes)}</dd></div>
    </dl>
    <section className='panel' aria-labelledby='duplicate-groups-title'>
      <h3 id='duplicate-groups-title'>精确重复分组 <span>按原始字节 SHA-256 与固定代表复核</span></h3>
      <p className='muted'>逻辑重复体积不等于可在硬盘上回收的空间。ProjectSight 不会自动删除文件。</p>
      <ul className='records duplicates'>
        {visibleGroups.map((group, index) => <li key={start + index}>
          <details>
            <summary>
              <code>{group.members[0]}</code>
              <span className='pill'>{count(group.members.length)} 个文件</span>
              <span className='muted'>每组 {size(group.size)} · 重复 {size(group.duplicate_logical_bytes)}</span>
            </summary>
            <p className='muted'>SHA-256 <code>{digestPrefix(group)}</code></p>
            <ul>{group.members.slice(0, memberPreviewLimit).map((member) => <li key={member}><code>{member}</code></li>)}</ul>
            {group.members.length > memberPreviewLimit &&
              <p className='muted'>该组另有 {count(group.members.length - memberPreviewLimit)} 个成员未展开。</p>}
          </details>
        </li>)}
      </ul>
      {groups.length > groupPageSize && <div className='actions'>
        <button disabled={page === 0} onClick={() => setPage(page - 1)}>上一页</button>
        <span>{count(start + 1)}–{count(Math.min(start + groupPageSize, groups.length))} / {count(groups.length)} 组</span>
        <button disabled={start + groupPageSize >= groups.length} onClick={() => setPage(page + 1)}>下一页</button>
      </div>}
    </section>
  </>;
}
