/* Offline check of the original xperf ETL, not an I/O correlator. */
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <evntrace.h>
#include <evntcons.h>
#include <stdio.h>

static ULONGLONG events;
static ULONG buffers_read;

static void WINAPI event_record(EVENT_RECORD *record)
{
    (void)record;
    ++events;
}

static ULONG WINAPI buffer_record(EVENT_TRACE_LOGFILEW *log)
{
    buffers_read = log->BuffersRead;
    return TRUE;
}

int wmain(int argc, wchar_t **argv)
{
    if (argc != 2) {
        fputs("usage: trace-health.exe <original kernel.etl>\n", stderr);
        return 1;
    }
    EVENT_TRACE_LOGFILEW log = {0};
    log.LogFileName = argv[1];
    log.ProcessTraceMode = PROCESS_TRACE_MODE_EVENT_RECORD;
    log.EventRecordCallback = event_record;
    log.BufferCallback = buffer_record;
    TRACEHANDLE handle = OpenTraceW(&log);
    if (handle == INVALID_PROCESSTRACE_HANDLE) {
        fprintf(stderr, "OpenTraceW error=%lu\n", GetLastError());
        return 1;
    }
    const TRACE_LOGFILE_HEADER header = log.LogfileHeader;
    ULONG status = ProcessTrace(&handle, 1, NULL, NULL);
    ULONG close_status = CloseTrace(handle);
    printf("mode=0x%08lX maximum-file-MiB=%lu pointer-size=%lu start-filetime=%lld end-filetime=%lld\n"
           "events=%llu buffers-read=%lu buffers-written=%lu events-lost=%lu buffers-lost=%lu "
           "process-status=%lu close-status=%lu\n",
           header.LogFileMode, header.MaximumFileSize, header.PointerSize,
           header.StartTime.QuadPart, header.EndTime.QuadPart,
           events, buffers_read, header.BuffersWritten, header.EventsLost, header.BuffersLost,
           status, close_status);
    const ULONG disallowed_modes = EVENT_TRACE_FILE_MODE_CIRCULAR | EVENT_TRACE_FILE_MODE_APPEND |
                                   EVENT_TRACE_FILE_MODE_NEWFILE | EVENT_TRACE_BUFFERING_MODE;
    if (status != ERROR_SUCCESS || close_status != ERROR_SUCCESS || events == 0 || buffers_read == 0 ||
        header.BuffersWritten == 0 || !log.IsKernelTrace || header.PointerSize != 8 || header.StartTime.QuadPart <= 0 ||
        header.EndTime.QuadPart <= header.StartTime.QuadPart || header.MaximumFileSize != 0 ||
        (header.LogFileMode & EVENT_TRACE_FILE_MODE_SEQUENTIAL) == 0 ||
        (header.LogFileMode & disallowed_modes) != 0 || header.EventsLost != 0 || header.BuffersLost != 0) {
        fputs("ETL health not proven; do not infer absence of I/O\n", stderr);
        return 1;
    }
    return 0;
}
