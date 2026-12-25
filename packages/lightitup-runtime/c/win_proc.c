#ifdef _WIN32
#include "win_proc.h"
#include <windows.h>
#include <stdlib.h>
#include <string.h>

int64_t liup_proc_run_ndjson(
    const uint8_t *argv_nul,
    size_t argv_len,
    const uint8_t *cwd,
    size_t cwd_len,
    const uint8_t *stdin_bytes,
    size_t stdin_len,
    uint64_t timeout_ms,
    uint8_t *out,
    size_t out_cap
) {
    if (!argv_nul || argv_len == 0 || !out || out_cap == 0) return -1;

    /* Build quoted command line from NUL-separated UTF-8 argv */
    size_t cmd_cap = argv_len * 2 + 64;
    char *cmd_utf8 = (char *)calloc(cmd_cap, 1);
    if (!cmd_utf8) return -2;
    size_t pos = 0;
    int first = 1;
    for (size_t i = 0; i < argv_len; ) {
        size_t len = 0;
        while (i + len < argv_len && argv_nul[i + len] != 0) len++;
        if (len > 0) {
            if (!first && pos + 1 < cmd_cap) cmd_utf8[pos++] = ' ';
            first = 0;
            if (pos + 1 < cmd_cap) cmd_utf8[pos++] = '"';
            for (size_t j = 0; j < len && pos + 2 < cmd_cap; j++) {
                char ch = (char)argv_nul[i + j];
                if (ch == '"') cmd_utf8[pos++] = '\\';
                cmd_utf8[pos++] = ch;
            }
            if (pos + 1 < cmd_cap) cmd_utf8[pos++] = '"';
        }
        i += len + 1;
    }

    int wlen = MultiByteToWideChar(CP_UTF8, 0, cmd_utf8, -1, NULL, 0);
    wchar_t *wcmd = (wchar_t *)calloc((size_t)(wlen > 0 ? wlen : 1), sizeof(wchar_t));
    if (wlen > 0) MultiByteToWideChar(CP_UTF8, 0, cmd_utf8, -1, wcmd, wlen);
    free(cmd_utf8);

    wchar_t *wcwd = NULL;
    if (cwd && cwd_len > 0) {
        char *cu = (char *)calloc(cwd_len + 1, 1);
        memcpy(cu, cwd, cwd_len);
        int cw = MultiByteToWideChar(CP_UTF8, 0, cu, -1, NULL, 0);
        if (cw > 0) {
            wcwd = (wchar_t *)calloc((size_t)cw, sizeof(wchar_t));
            MultiByteToWideChar(CP_UTF8, 0, cu, -1, wcwd, cw);
        }
        free(cu);
    }

    SECURITY_ATTRIBUTES sa;
    sa.nLength = sizeof(sa);
    sa.bInheritHandle = TRUE;
    sa.lpSecurityDescriptor = NULL;

    HANDLE in_r = NULL, in_w = NULL, out_r = NULL, out_w = NULL;
    if (!CreatePipe(&in_r, &in_w, &sa, 0) || !CreatePipe(&out_r, &out_w, &sa, 0)) {
        if (in_r) CloseHandle(in_r); if (in_w) CloseHandle(in_w);
        if (out_r) CloseHandle(out_r); if (out_w) CloseHandle(out_w);
        free(wcmd); free(wcwd);
        return -3;
    }
    SetHandleInformation(in_w, HANDLE_FLAG_INHERIT, 0);
    SetHandleInformation(out_r, HANDLE_FLAG_INHERIT, 0);

    STARTUPINFOW si;
    PROCESS_INFORMATION pi;
    ZeroMemory(&si, sizeof(si));
    ZeroMemory(&pi, sizeof(pi));
    si.cb = sizeof(si);
    si.dwFlags = STARTF_USESTDHANDLES;
    si.hStdInput = in_r;
    si.hStdOutput = out_w;
    si.hStdError = NULL;

    BOOL ok = CreateProcessW(NULL, wcmd, NULL, NULL, TRUE, CREATE_NO_WINDOW, NULL, wcwd, &si, &pi);
    CloseHandle(in_r);
    CloseHandle(out_w);
    free(wcmd);
    free(wcwd);
    if (!ok) {
        CloseHandle(in_w);
        CloseHandle(out_r);
        return -4;
    }

    if (stdin_bytes && stdin_len > 0) {
        DWORD written = 0;
        WriteFile(in_w, stdin_bytes, (DWORD)stdin_len, &written, NULL);
    }
    CloseHandle(in_w);

    DWORD wait_ms = (DWORD)(timeout_ms < 250ULL ? 250ULL : (timeout_ms > 60000ULL ? 60000ULL : timeout_ms));
    DWORD got = 0;
    DWORD avail = 0;
    ULONGLONG deadline = GetTickCount64() + wait_ms;
    int timed_out = 0;
    for (;;) {
        if (PeekNamedPipe(out_r, NULL, 0, NULL, &avail, NULL) && avail > 0 && got < out_cap) {
            DWORD want = (DWORD)(out_cap - got);
            if (avail < want) want = avail;
            DWORD n = 0;
            if (ReadFile(out_r, out + got, want, &n, NULL) && n > 0) got += n;
            continue;
        }
        if (WaitForSingleObject(pi.hProcess, 10) == WAIT_OBJECT_0) {
            while (PeekNamedPipe(out_r, NULL, 0, NULL, &avail, NULL) && avail > 0 && got < out_cap) {
                DWORD n = 0;
                if (!ReadFile(out_r, out + got, (DWORD)(out_cap - got), &n, NULL) || n == 0) break;
                got += n;
            }
            break;
        }
        if (GetTickCount64() >= deadline) {
            timed_out = 1;
            break;
        }
    }
    TerminateProcess(pi.hProcess, 1);
    WaitForSingleObject(pi.hProcess, 500);
    CloseHandle(pi.hProcess);
    CloseHandle(pi.hThread);
    CloseHandle(out_r);
    return timed_out ? -10 : (int64_t)got;
}
#endif
