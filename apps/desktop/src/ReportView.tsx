import { useState } from 'react';
import { count, size, type Report, type Summary } from './preview.js';

const pageSize = 25;

export function reportStatus(summary: Summary) {
  if (!summary.complete) return '结果不完整';
  return summary.skipped_entries > 0 ? '已完成，有跳过项' : '已完成';
}

export function ReportView({ report }: { report: Report }) {
  const [query, setQuery] = useState('');
  const [severity, setSeverity] = useState('');
  const [page, setPage] = useState(0);
  const summary = report.summary;
  const term = query.trim().toLowerCase();
  const matches = report.findings.filter((finding) =>
    (!severity || finding.severity === severity) &&
    (!term || [finding.path, finding.rule_id, finding.message].some((value) => value.toLowerCase().includes(term))),
  );
  const start = page * pageSize;
  const stats = [
    ['文件', count(summary.files)], ['目录', count(summary.directories)], ['项目体积', size(summary.bytes)],
    ['物理行', count(summary.physical_lines)], ['文本', count(summary.text_files)], ['二进制', count(summary.binary_files)],
    ['无法读取', count(summary.unreadable_files)], ['跳过项', count(summary.skipped_entries)],
  ];

  return <>
    <p className={summary.complete ? 'pill' : 'pill warning'}>{reportStatus(summary)}</p>
    <dl className='metrics'>{stats.map(([label, value]) => <div key={label}><dt>{label}</dt><dd>{value}</dd></div>)}</dl>
    <section className='panel' aria-labelledby='findings-title'>
      <h3 id='findings-title'>问题明细 <span>{count(summary.findings)}</span></h3>
      {report.findings.length === 0 ? <p>本次报告没有记录问题。</p> : <>
        <div className='actions'>
          <label>搜索问题 <input type='search' value={query} placeholder='路径、规则或说明' onChange={(event) => { setQuery(event.target.value); setPage(0); }} /></label>
          <label>严重程度 <select value={severity} onChange={(event) => { setSeverity(event.target.value); setPage(0); }}>
            <option value=''>全部</option>
            {Array.from(new Set(report.findings.map((finding) => finding.severity))).sort().map((value) => <option key={value}>{value}</option>)}
          </select></label>
        </div>
        {matches.length === 0 ? <p>没有符合筛选条件的问题。</p> : <ul className='records'>
          {matches.slice(start, start + pageSize).map((finding, index) => <li key={start + index}>
            <details>
              <summary><code>{finding.path}:{finding.line}</code><span className='pill warning'>{finding.severity}</span></summary>
              <p>{finding.message}</p><p className='muted'>规则 <code>{finding.rule_id}</code> · 测量长度 {count(finding.measured_length)}</p>
            </details>
          </li>)}
        </ul>}
        {matches.length > pageSize && <div className='actions'>
          <button disabled={page === 0} onClick={() => setPage(page - 1)}>上一页</button>
          <span>{count(start + 1)}–{count(Math.min(start + pageSize, matches.length))} / {count(matches.length)}</span>
          <button disabled={start + pageSize >= matches.length} onClick={() => setPage(page + 1)}>下一页</button>
        </div>}
      </>}
    </section>
    <section className='panel' aria-labelledby='extensions-title'>
      <h3 id='extensions-title'>扩展名分布</h3>
      {report.extensions.length === 0 ? <p>没有可统计的文件。</p> : <div className='table-scroll'>
        <table><thead><tr><th scope='col'>扩展名</th><th scope='col'>文件</th><th scope='col'>体积</th></tr></thead>
          <tbody>{report.extensions.map((entry) => <tr key={entry.extension}>
            <th scope='row'><code>{entry.extension || '无扩展名'}</code></th><td>{count(entry.files)}</td><td>{size(entry.bytes)}</td>
          </tr>)}</tbody>
        </table>
      </div>}
    </section>
    {(summary.errors > 0 || report.limitations.length > 0) && <section className='panel' aria-labelledby='diagnostics-title'>
      <h3 id='diagnostics-title'>扫描诊断 <span>{count(summary.errors)} 项错误</span></h3>
      <ul className='records'>{report.limitations.map((message, index) => <li key={index}>{message}</li>)}</ul>
      {report.errors.length > 0 && <details><summary>已保留的错误明细</summary><ul className='records'>
        {report.errors.map((entry, index) => <li key={index}><code>{entry.path} · {entry.code}</code><p>{entry.message}</p></li>)}
      </ul></details>}
    </section>}
  </>;
}
