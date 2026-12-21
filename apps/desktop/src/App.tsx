import { useRef, useState } from 'react';
import { count, preview, previewError, size, type HistoryPage, type Progress, type Report } from './preview.js';
import { ReportView, reportStatus } from './ReportView.js';

type View = 'scan' | 'result' | 'history';
type Task = 'selecting' | 'scanning' | 'history' | 'exporting';
type Notice = { message: string; error?: boolean };
type DisplayReport = { id: string | null; report: Report; warning?: string | null };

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
    return run('scanning', async () => {
      const scan = {};
      activeScan.current = scan;
      setProgress(null);
      setCancelState(null);
      try {
        const outcome = await preview.scan((snapshot) => {
          if (activeScan.current === scan) setProgress(snapshot);
        });
        setDisplay({ id: null, report: outcome.report, warning: outcome.history_error });
        setView('result');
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

  function showHistory(cursor: string | null) {
    setView('history');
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

  const busy = task !== null;
  return <div className='shell'>
    <aside className='sidebar'>
      <h1>ProjectSight</h1>
      <nav aria-label='工作区'>
        <button disabled={busy} aria-current={view === 'scan' ? 'page' : undefined} onClick={() => setView('scan')}>扫描工作台</button>
        <button disabled={busy || !display} aria-current={view === 'result' ? 'page' : undefined} onClick={() => setView('result')}>扫描结果</button>
        <button disabled={busy} aria-current={view === 'history' ? 'page' : undefined} onClick={() => { void showHistory(null); }}>扫描历史</button>
      </nav>
      <p className='muted'>Windows NTFS 开发预览</p>
    </aside>
    <main>
      {notice && <p className={notice.error ? 'notice warning' : 'notice'} role={notice.error ? 'alert' : 'status'}>{notice.message}</p>}
      {view === 'scan' && <>
        <header><h2>扫描工作台</h2><p>选择一个本地 NTFS 文件夹，离线检查项目文件。</p></header>
        <section className='panel' aria-labelledby='project-title'>
          <h3 id='project-title'>项目目录</h3>
          <p className='project-name'>{project ?? '尚未选择目录'}</p>
          <div className='actions'>
            <button disabled={busy} onClick={() => { void chooseProject(); }}>{task === 'selecting' ? '正在选择目录…' : '选择项目目录'}</button>
            <button className='primary' disabled={!project || busy} onClick={() => { void scanProject(); }}>开始扫描</button>
            {task === 'scanning' && <button disabled={cancelState !== null} onClick={() => { void cancelScan(); }}>取消扫描</button>}
          </div>
        </section>
        {task === 'scanning' && <section className='panel' aria-labelledby='progress-title'>
          <h3 id='progress-title' role='status'>
            {cancelState === 'finishing' ? '扫描正在收尾' : cancelState === 'requesting' ? '正在处理取消请求…' : '扫描进行中'}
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
      {view === 'history' && <>
        <header><h2>扫描历史</h2><p>打开此前保存在本机的报告。</p></header>
        <section className='panel' aria-label='历史记录' aria-busy={task === 'history'}>
          {task === 'history' && <p role='status'>正在读取历史…</p>}
          {history && history.entries.length === 0 && <p>当前没有扫描记录。</p>}
          {history && history.entries.length > 0 && <ul className='records history'>
            {history.entries.map((entry) => <li key={entry.id}>
              <div><strong>扫描 #{entry.id}</strong><p className='muted'><time dateTime={entry.created_at}>{new Date(entry.created_at).toLocaleString('zh-CN')}</time> · {reportStatus(entry.summary)}</p></div>
              <span>{count(entry.summary.files)} 个文件 · {count(entry.summary.findings)} 项问题</span>
              <button disabled={busy} aria-label={'打开报告 #' + entry.id} onClick={() => { void showReport(entry.id); }}>打开报告</button>
            </li>)}
          </ul>}
          <div className='actions'>
            <button disabled={busy} onClick={() => { void showHistory(null); }}>{before ? '返回最新' : '刷新历史'}</button>
            {history?.next_before && <button disabled={busy} onClick={() => { void showHistory(history.next_before); }}>更早记录</button>}
          </div>
        </section>
      </>}
    </main>
  </div>;
}
