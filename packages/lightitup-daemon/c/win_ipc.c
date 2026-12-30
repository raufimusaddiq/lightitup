#ifdef _WIN32
#include "win_ipc.h"
#include <windows.h>
#include <sddl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static wchar_t *to_wide_n(const uint8_t *s, size_t n) {
    char *tmp = (char *)calloc(n + 1, 1);
    if (!tmp) return NULL;
    memcpy(tmp, s, n);
    int wl = MultiByteToWideChar(CP_UTF8, 0, tmp, -1, NULL, 0);
    wchar_t *w = (wchar_t *)calloc((size_t)(wl > 0 ? wl : 1), sizeof(wchar_t));
    if (wl > 0) MultiByteToWideChar(CP_UTF8, 0, tmp, -1, w, wl);
    free(tmp);
    return w;
}

int64_t liup_ipc_default_pipe(uint8_t *out, size_t out_cap) {
    const char *p = "\\\\.\\pipe\\lightitup";
    size_t n = strlen(p);
    if (n > out_cap) return -1;
    memcpy(out, p, n);
    return (int64_t)n;
}

int64_t liup_ipc_listen(const uint8_t *path, size_t path_len) {
    wchar_t *wpath = to_wide_n(path, path_len);
    if (!wpath) return -1;
    SECURITY_ATTRIBUTES sa;
    ZeroMemory(&sa, sizeof(sa));
    sa.nLength = sizeof(sa);
    PSECURITY_DESCRIPTOR psd = NULL;
    /* Owner-only DACL (OW = creator/owner generic all) */
    if (ConvertStringSecurityDescriptorToSecurityDescriptorW(L"D:(A;;GA;;;OW)", SDDL_REVISION_1, &psd, NULL)) {
        sa.lpSecurityDescriptor = psd;
    }
    HANDLE h = CreateNamedPipeW(
        wpath,
        PIPE_ACCESS_DUPLEX,
        PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
        PIPE_UNLIMITED_INSTANCES,
        65536, 65536, 0,
        psd ? &sa : NULL
    );
    if (psd) LocalFree(psd);
    free(wpath);
    return (h == INVALID_HANDLE_VALUE) ? -2 : (int64_t)(uintptr_t)h;
}

int64_t liup_ipc_accept(int64_t server, uint64_t timeout_ms) {
    (void)timeout_ms;
    if (server <= 0) return -1;
    HANDLE h = (HANDLE)(uintptr_t)server;
    BOOL ok = ConnectNamedPipe(h, NULL) ? TRUE : (GetLastError() == ERROR_PIPE_CONNECTED);
    return ok ? (server + 1) : -2;
}

int64_t liup_ipc_read_line(int64_t conn, uint8_t *out, size_t out_cap, uint64_t timeout_ms) {
    (void)timeout_ms;
    if (conn <= 1 || !out || out_cap == 0) return -1;
    HANDLE h = (HANDLE)(uintptr_t)(conn - 1);
    size_t got = 0;
    while (got < out_cap) {
        uint8_t ch = 0;
        DWORD n = 0;
        if (!ReadFile(h, &ch, 1, &n, NULL) || n == 0) break;
        if (ch == '\n') break;
        if (ch != '\r') out[got++] = ch;
    }
    return (int64_t)got;
}

int64_t liup_ipc_write_all(int64_t conn, const uint8_t *data, size_t data_len) {
    if (conn <= 1) return -1;
    HANDLE h = (HANDLE)(uintptr_t)(conn - 1);
    DWORD written = 0;
    if (!WriteFile(h, data, (DWORD)data_len, &written, NULL)) return -2;
    return (int64_t)written;
}

void liup_ipc_close(int64_t handle, const uint8_t *unlink_path, size_t unlink_len) {
    if (handle <= 0) return;
    if (!unlink_path || unlink_len == 0) {
        DisconnectNamedPipe((HANDLE)(uintptr_t)(handle - 1));
    } else {
        CloseHandle((HANDLE)(uintptr_t)handle);
    }
}

int64_t liup_ipc_client_call(
    const uint8_t *path,
    size_t path_len,
    const uint8_t *req_line,
    size_t req_len,
    uint8_t *out,
    size_t out_cap,
    uint64_t timeout_ms
) {
    (void)timeout_ms;
    wchar_t *wpath = to_wide_n(path, path_len);
    if (!wpath) return -1;
    HANDLE h = CreateFileW(wpath, GENERIC_READ | GENERIC_WRITE, 0, NULL, OPEN_EXISTING, 0, NULL);
    free(wpath);
    if (h == INVALID_HANDLE_VALUE) return -2;
    DWORD written = 0;
    WriteFile(h, req_line, (DWORD)req_len, &written, NULL);
    if (req_len == 0 || req_line[req_len - 1] != '\n') WriteFile(h, "\n", 1, &written, NULL);
    size_t got = 0;
    while (got < out_cap) {
        uint8_t ch = 0;
        DWORD n = 0;
        if (!ReadFile(h, &ch, 1, &n, NULL) || n == 0) break;
        if (ch == '\n') break;
        if (ch != '\r') out[got++] = ch;
    }
    CloseHandle(h);
    return (int64_t)got;
}

int64_t liup_ipc_tcp_listen_loopback(uint16_t port) {
    (void)port;
    return -1;
}
#endif
