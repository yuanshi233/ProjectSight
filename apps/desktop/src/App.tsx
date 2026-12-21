import { useRef, useState } from 'react';
import { DiffView } from './DiffView.js';
import { DuplicateView } from './DuplicateView.js';
import {
  count, preview, previewError, size,
  type HistoryEntry, type HistoryPage, type Progress, type Report, type ReportDiff, type ScanOutcome,
} from './preview.js';
import { ReportView, reportStatus } from './ReportView.js';

type View = 'scan' | 'result' | 'duplicates' | 'history' | 'diff';
type Task = 'selecting' | 'scanning' | 'analyzing' | 'history' | 'comparing' | 'exporting';
type Notice = { message: string; error?: boolean };
type DisplayReport = { id: string | null; report: Report; warning?: string | null };
type ReportComparison = { previousId: string; currentId: string; result: ReportDiff };

function earlierRecord(left: string, right: string) {
  return BigInt(left) < BigInt(right);
}

export function App() {
  const [view, setView] = useState<View>('scan');
  const [task, setTask] = useState<Task | null>(null);
  const [project, setProject] = useState<string | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [cancelState, setCancelState] = useState<'requesting' | 'finishing' | null>(null);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [display, setDisplay] = useState<DisplayReport | null>(null);
  const [history, setHistory] = useState<HistoryPage | null>(null);
  const [before, setBefore] = useState<string | null>(null);
  const [compareBase, setCompareBase] = useState<HistoryEntry | null>(null);
  const [sameProjectConfirmed, setSameProjectConfirmed] = useState(false);
  const [comparison, setComparison] = useState<ReportComparison | null>(null);
  const activeScan = useRef<object | null>(null);

  async function run(activity: Task, operation: () => Promise<void>) {
    setNotice(null);
    setTask(activity);
    try {
      await operation();
    } catch (error) {
      const issue = previewError(error);
      setNotice({ message: issue.message, error: issue.code !== 'scan_cancelled' });
    } finally {
      setTask(null);
    }
  }

  function chooseProject() {
    return run('selecting', async () => {
      const selected = await preview.choose();
      if (!selected) return;
      setProject(selected.name);
      setProgress(null);
      setDisplay(null);
    });
  }

  function scanProject() {
    return runProjectOperation('scanning', preview.scan, 'result');
  }

  function analyzeDuplicates() {
    return runProjectOperation('analyzing', preview.analyzeDuplicates, 'duplicates');
  }

  function runProjectOperation(
    activity: 'scanning' | 'analyzing',
    operation: (onProgress: (snapshot: Progress) => void) => Promise<ScanOutcome>,
    resultView: 'result' | 'duplicates',
  ) {
    return run(activity, async () => {
      const scan = {};
      activeScan.current = scan;
      setProgress(null);
      setCancelState(null);
      try {
        const outcome = await operation((snapshot) => {
          if (activeScan.current === scan) setProgress(snapshot);
        });
        setDisplay({ id: null, report: outcome.report, warning: outcome.history_error });
        setView(resultView);
        if (outcome.id !== null) setNotice({ message: '已保存至扫描历史。' });
      } finally {
        activeScan.current = null;
        setCancelState(null);
      }
    });
  }

  async function cancelScan() {
    const scan = activeScan.current;
    if (!scan) return;
    setCancelState('requesting');
    try {
      await preview.cancel();
    } catch (error) {
      if (activeScan.current !== scan) return;
      const issue = previewError(error);
      setNotice({ message: issue.message, error: issue.code !== 'too_late' });
      setCancelState(issue.code === 'too_late' ? 'finishing' : null);
    }
  }

  function selectCompareBase(entry: HistoryEntry) {
    setCompareBase(entry);
    setSameProjectConfirmed(false);
  }

  function clearCompareBase() {
    setCompareBase(null);
    setSameProjectConfirmed(false);
  }

  function showHistory(cursor: string | null) {
    setView('history');
    clearCompareBase();
    return run('history', async () => {
      setHistory(await preview.list(cursor));
      setBefore(cursor);
    });
  }

  function showReport(id: string) {
    return run('history', async () => {
      setDisplay({ id, report: await preview.load(id) });
      setView('result');
    });
  }

  function exportReport(id: string | null) {
    return run('exporting', async () => {
      if (await preview.export(id)) setNotice({ message: 'JSON 报告已导出。' });
    });
  }

  function compareReports(selected: HistoryEntry, other: HistoryEntry) {
    const [previous, current] = earlierRecord(selected.id, other.id)
      ? [selected, other] : [other, selected];
    return run('comparing', async () => {
      const result = await preview.compare(previous.id, current.id, sameProjectConfirmed);
      setComparison({ previousId: previous.id, currentId: current.id, result });
      clearCompareBase();
      setView('diff');
    });
  }

  const busy = task !== null;
  return <div className='shell'>
    <aside className='sidebar'>
      <h1>ProjectSight</h1>
      <nav aria-label='工作区'>
        <button disabled={busy} aria-current={view === 'scan' ? 'page' : undefined} onClick={() => setView('scan')}>扫描工作台</button>
        <button disabled={busy || !display} aria-current={view === 'result' ? 'page' : undefined} onClick={() => setView('result')}>扫描结果</button>
        <button disabled={busy || !display} aria-current={view === 'duplicates' ? 'page' : undefined} onClick={() => setView('duplicates')}>重复文件</button>
        <button disabled={busy} aria-current={view === 'history' ? 'page' : undefined} onClick={() => { void showHistory(null); }}>扫描历史</button>
        <button disabled={busy || !comparison} aria-current={view === 'diff' ? 'page' : undefined} onClick={() => setView('diff')}>报告对比</button>
      </nav>
      <p className='muted'>本地受限文件系统开发预览</p>
    </aside>
    <main>
      {notice && <p className={notice.error ? 'notice warning' : 'notice'} role={notice.error ? 'alert' : 'status'}>{notice.message}</p>}
      {view === 'scan' && <>
        <header><h2>扫描工作台</h2><p>选择一个本地 NTFS 或 ext4 文件夹，离线检查项目文件。</p></header>
        <section className='panel' aria-labelledby='project-title'>
          <h3 id='project-title'>项目目录</h3>
          <p className='project-name'>{project ?? '尚未选择目录'}</p>
          <div className='actions'>
            <button disabled={busy} onClick={() => { void chooseProject(); }}>{task === 'selecting' ? '正在选择目录…' : '选择项目目录'}</button>
            <button className='primary' disabled={!project || busy} onClick={() => { void scanProject(); }}>开始扫描</button>
            <button disabled={!project || busy} onClick={() => { void analyzeDuplicates(); }}>分析重复文件</button>
            {(task === 'scanning' || task === 'analyzing') && <button disabled={cancelState !== null} onClick={() => { void cancelScan(); }}>取消扫描</button>}
          </div>
        </section>
        {(task === 'scanning' || task === 'analyzing') && <section className='panel' aria-labelledby='progress-title'>
          <h3 id='progress-title' role='status'>
            {cancelState === 'finishing' ? '操作正在收尾' : cancelState === 'requesting' ? '正在处理取消请求…' : task === 'analyzing' ? '正在分析精确重复文件' : '扫描进行中'}
          </h3>
          {progress ? <dl className='metrics scan-progress'>
            <div><dt>文件</dt><dd>{count(progress.files)}</dd></div><div><dt>目录</dt><dd>{count(progress.directories)}</dd></div>
            <div><dt>体积</dt><dd>{size(progress.bytes)}</dd></div><div><dt>跳过项</dt><dd>{count(progress.skipped_entries)}</dd></div>
          </dl> : <p>正在检查目录与访问权限。</p>}
        </section>}
      </>}
      {view === 'result' && display && <>
        <header className='result-header'>
          <div><h2>{display.id === null ? '扫描结果' : '历史报告 #' + display.id}</h2>
          {display.id === null && <p>{project}</p>}</div>
          <button className='primary' disabled={busy} onClick={() => { void exportReport(display.id); }}>{task === 'exporting' ? '正在导出…' : '导出 JSON'}</button>
        </header>
        {display.warning && <p className='notice warning' role='alert'>{display.warning} 当前仍可查看和导出。</p>}
        <ReportView key={display.id ?? 'current'} report={display.report} />
      </>}
      {view === 'duplicates' && display && <>
        <header className='result-header'>
          <div><h2>{display.id === null ? '重复文件分析' : '历史报告重复文件 #' + display.id}</h2>
          {display.id === null && <p>{project}</p>}</div>
          <button className='primary' disabled={busy} onClick={() => { void exportReport(display.id); }}>{task === 'exporting' ? '正在导出…' : '导出 JSON'}</button>
        </header>
        {display.warning && <p className='notice warning' role='alert'>{display.warning} 当前仍可查看和导出。</p>}
        <DuplicateView key={display.id ?? 'current'} report={display.report} />
      </>}
      {view === 'history' && <>
        <header><h2>扫描历史</h2><p>打开此前保存在本机的报告。</p></header>
        <section className='panel' aria-label='对比设置'>
          <label className='check-row'>
            <input type='checkbox' checked={sameProjectConfirmed} onChange={(event) => setSameProjectConfirmed(event.target.checked)} />
            旧记录缺少项目身份时，确认两份报告来自同一项目
          </label>
          <p className='muted'>新记录会自动核对本机项目对象身份；项目不同或覆盖不一致时不会报告“已解决”。</p>
          {compareBase && <div className='actions'>
            <span>已选择基准报告 #{compareBase.id}，请选择另一份报告。</span>
            <button onClick={clearCompareBase}>取消基准</button>
          </div>}
        </section>
        <section className='panel' aria-label='历史记录' aria-busy={task === 'history'}>
          {task === 'history' && <p role='status'>正在读取历史…</p>}
          {history && history.entries.length === 0 && <p>当前没有扫描记录。</p>}
          {history && history.entries.length > 0 && <ul className='records history'>
            {history.entries.map((entry) => <li key={entry.id}>
              <div><strong>扫描 #{entry.id}</strong><p className='muted'><time dateTime={entry.created_at}>{new Date(entry.created_at).toLocaleString('zh-CN')}</time> · {reportStatus(entry.summary)}</p></div>
              <span>{count(entry.summary.files)} 个文件 · {count(entry.summary.findings)} 项问题</span>
              <div className='record-actions'>
                <button disabled={busy} aria-label={'打开报告 #' + entry.id} onClick={() => { void showReport(entry.id); }}>打开报告</button>
                {(!compareBase || compareBase.id !== entry.id) && <button disabled={busy} onClick={() => compareBase ? void compareReports(compareBase, entry) : selectCompareBase(entry)}>
                  {compareBase ? `对比 #${compareBase.id} 与 #${entry.id}` : '选为对比基准'}
                </button>}
                {compareBase?.id === entry.id && <button disabled={busy} onClick={clearCompareBase}>取消基准</button>}
              </div>
            </li>)}
          </ul>}
          <div className='actions'>
            <button disabled={busy} onClick={() => { void showHistory(null); }}>{before ? '返回最新' : '刷新历史'}</button>
            {history?.next_before && <button disabled={busy} onClick={() => { void showHistory(history.next_before); }}>更早记录</button>}
          </div>
        </section>
      </>}
      {view === 'diff' && comparison && <>
        <header>
          <h2>报告对比 #{comparison.previousId} → #{comparison.currentId}</h2>
          <p>差异只来自已保存的扫描事实；不可比时不会推断问题已解决。</p>
        </header>
        <DiffView diff={comparison.result} />
      </>}
    </main>
  </div>;
}
