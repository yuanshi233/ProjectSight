import { Channel, invoke } from '@tauri-apps/api/core';

export type Progress = { files: number; directories: number; bytes: number; skipped_entries: number };

export type Summary = Progress & {
  text_files: number; binary_files: number; unreadable_files: number; physical_lines: number;
  findings: number; errors: number; complete: boolean;
};

export type Finding = {
  rule_id: string; severity: string; path: string; line: number; measured_length: number; message: string;
};

export type DuplicateGroup = {
  size: number;
  sha256: number[];
  members: string[];
  duplicate_logical_bytes: number;
};

export type Report = {
  schema_version: string; tool_version: string; mode: string; summary: Summary;
  extensions: { extension: string; files: number; bytes: number }[];
  findings: Finding[];
  duplicates?: DuplicateGroup[];
  errors: { code: string; path: string; message: string }[];
  limitations: string[];
};

export type HistoryEntry = {
  id: string; created_at: string; project_key: string | null; summary: Summary;
};

export type HistoryPage = {
  entries: HistoryEntry[];
  next_before: string | null;
};

export type IncomparableReason = {
  code: string;
  previous?: string;
  current?: string;
  previous_skipped?: number;
  current_skipped?: number;
  previous_unreadable?: number;
  current_unreadable?: number;
  previous_limitations?: string[];
  current_limitations?: string[];
};

export type ReportDiff = {
  comparable: boolean;
  incomparable_reasons: IncomparableReason[];
  added: Finding[];
  persistent: { previous: Finding; current: Finding }[];
  resolved: Finding[];
  severity_changed: { previous: Finding; current: Finding }[];
  counts: { added: number; persistent: number; resolved: number; severity_changed: number };
};

export type ScanOutcome = { id: string | null; report: Report; history_error: string | null };

export const preview = {
  choose: () => invoke<{ name: string } | null>('choose_preview_project'),
  scan: (onProgress: (progress: Progress) => void) =>
    invoke<ScanOutcome>('start_preview_scan', { progress: new Channel<Progress>(onProgress) }),
  analyzeDuplicates: (onProgress: (progress: Progress) => void) =>
    invoke<ScanOutcome>('start_preview_duplicate_analysis', { progress: new Channel<Progress>(onProgress) }),
  cancel: () => invoke<void>('cancel_preview_scan'),
  list: (before: string | null) => invoke<HistoryPage>('list_preview_history', { before }),
  load: (id: string) => invoke<Report>('load_preview_report', { id }),
  compare: (previousId: string, currentId: string, sameProjectConfirmed: boolean) =>
    invoke<ReportDiff>('compare_preview_reports', { previousId, currentId, sameProjectConfirmed }),
  export: (id: string | null) => invoke<boolean>('export_preview_report', { id }),
};

export function previewError(error: unknown): { code: string; message: string } {
  if (error && typeof error === 'object' && 'code' in error && 'message' in error &&
      typeof error.code === 'string' && typeof error.message === 'string') {
    return { code: error.code, message: error.message };
  }
  return { code: 'ipc_unavailable', message: '无法连接 ProjectSight 桌面服务。请重新打开应用后重试。' };
}

const number = new Intl.NumberFormat('zh-CN');
export const count = (value: number) => number.format(value);

export function size(bytes: number): string {
  if (bytes < 1024) return count(bytes) + ' B';
  const index = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), 3);
  return (bytes / 1024 ** index).toLocaleString('zh-CN', { maximumFractionDigits: 1 }) +
    ' ' + ['B', 'KiB', 'MiB', 'GiB'][index];
}
