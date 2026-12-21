import type { ReactNode } from 'react';
import { count, type Finding, type IncomparableReason, type ReportDiff } from './preview.js';

const visibleLimit = 50;

const reasonLabels: Record<string, string> = {
  different_project: '两份报告未被证明来自同一项目。',
  schema_version_mismatch: '两份报告的数据版本不同，不能直接比较。',
  tool_version_mismatch: '两份报告由不同的 ProjectSight 版本生成。',
  mode_mismatch: '两份报告的运行模式不同。',
  previous_incomplete: '基准报告不完整，缺失问题不能视为已解决。',
  current_incomplete: '当前报告不完整，不能据此判断问题已解决。',
  coverage_changed: '两次扫描的跳过项或无法读取文件数量不同。',
  limitations_mismatch: '两次扫描的平台或覆盖限制不同。',
};

function reasonDetail(reason: IncomparableReason) {
  if (reason.code === 'coverage_changed') {
    return `跳过 ${count(reason.previous_skipped ?? 0)} → ${count(reason.current_skipped ?? 0)}；无法读取 ${count(reason.previous_unreadable ?? 0)} → ${count(reason.current_unreadable ?? 0)}。`;
  }
  if (reason.code === 'schema_version_mismatch' || reason.code === 'tool_version_mismatch' || reason.code === 'mode_mismatch') {
    return `${reason.previous ?? ''} → ${reason.current ?? ''}`;
  }
  return '';
}

function FindingLine({ finding }: { finding: Finding }) {
  return <li>
    <code>{finding.path}:{finding.line}</code>
    <span className='pill warning'>{finding.severity}</span>
    <p>{finding.message}</p>
    <p className='muted'>规则 <code>{finding.rule_id}</code> · 测量长度 {count(finding.measured_length)}</p>
  </li>;
}

function bounded<T>(items: T[], render: (item: T, index: number) => ReactNode) {
  const shown = items.slice(0, visibleLimit).map(render);
  const omitted = items.length - shown.length;
  return <>
    <ul className='records'>{shown}</ul>
    {omitted > 0 && <p className='muted'>为保持界面有界，另有 {count(omitted)} 项未展开。</p>}
  </>;
}

export function DiffView({ diff }: { diff: ReportDiff }) {
  if (!diff.comparable) {
    return <section className='panel warning' aria-labelledby='incomparable-title'>
      <h3 id='incomparable-title'>当前两份报告不可比较</h3>
      <ul className='records'>{diff.incomparable_reasons.map((reason, index) => <li key={index}>
        <strong>{reasonLabels[reason.code] ?? '报告兼容性条件未满足。'}</strong>
        {reasonDetail(reason) && <p className='muted'>{reasonDetail(reason)}</p>}
      </li>)}</ul>
    </section>;
  }

  const stats = [
    ['新增', count(diff.counts.added)],
    ['持续', count(diff.counts.persistent)],
    ['已解决', count(diff.counts.resolved)],
    ['等级变化', count(diff.counts.severity_changed)],
  ];
  return <>
    <dl className='metrics'>{stats.map(([label, value]) => <div key={label}><dt>{label}</dt><dd>{value}</dd></div>)}</dl>
    {diff.counts.added > 0 && <section className='panel' aria-labelledby='diff-added-title'>
      <h3 id='diff-added-title'>新增问题 <span>{count(diff.counts.added)}</span></h3>
      {bounded(diff.added, (finding) => <FindingLine key={`${finding.rule_id}:${finding.path}:${finding.line}`} finding={finding} />)}
    </section>}
    {diff.counts.resolved > 0 && <section className='panel' aria-labelledby='diff-resolved-title'>
      <h3 id='diff-resolved-title'>已解决问题 <span>{count(diff.counts.resolved)}</span></h3>
      {bounded(diff.resolved, (finding) => <FindingLine key={`${finding.rule_id}:${finding.path}:${finding.line}`} finding={finding} />)}
    </section>}
    {diff.counts.severity_changed > 0 && <section className='panel' aria-labelledby='diff-severity-title'>
      <h3 id='diff-severity-title'>严重程度变化 <span>{count(diff.counts.severity_changed)}</span></h3>
      <ul className='records'>{diff.severity_changed.slice(0, visibleLimit).map((change, index) => <li key={index}>
        <code>{change.current.path}:{change.current.line}</code>
        <span className='pill warning'>{change.previous.severity} → {change.current.severity}</span>
        <p>{change.current.message}</p>
      </li>)}</ul>
      {diff.counts.severity_changed > visibleLimit && <p className='muted'>另有 {count(diff.counts.severity_changed - visibleLimit)} 项未展开。</p>}
    </section>}
    {diff.counts.persistent > 0 && <section className='panel' aria-labelledby='diff-persistent-title'>
      <h3 id='diff-persistent-title'>持续问题 <span>{count(diff.counts.persistent)}</span></h3>
      <p className='muted'>按规则、路径和规则说明匹配；行号移动不视为新问题。</p>
      {bounded(diff.persistent, (change, index) => <FindingLine key={index} finding={change.current} />)}
    </section>}
    {diff.counts.added + diff.counts.resolved + diff.counts.severity_changed === 0 &&
      <section className='panel'><p>两次可比扫描之间没有新增、解决或严重程度变化。</p></section>}
  </>;
}
