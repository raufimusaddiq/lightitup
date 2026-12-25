// Native Windows Win32 C11 desktop host shim for LightItUp (lightitup.win).
// Implements DPI V2 awareness, EnumDisplayMonitors, dynamic SHELLDLL_DefView discovery
// (Win10 / Win11 23H2 / Win11 24H2+), IDesktopWallpaper, SHQueryUserNotificationState,
// and HKCU\...\CurrentVersion\Run autostart.
#include "win_host.h"
#ifdef _WIN32

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef UNICODE
#define UNICODE
#endif
#ifndef _UNICODE
#define _UNICODE
#endif
#ifndef COBJMACROS
#define COBJMACROS
#endif

#include <windows.h>
#include <objbase.h>
#include <shobjidl.h>
#include <shellscalingapi.h>
#include <shellapi.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int64_t copy_str(const char *s, uint8_t *out_ptr, size_t out_len) {
    if (!s || !out_ptr || out_len == 0) return 0;
    size_t n = strlen(s);
    if (n > out_len) n = out_len;
    memcpy(out_ptr, s, n);
    return (int64_t)n;
}

static size_t wide_to_utf8(const wchar_t *ws, char *buf, size_t cap) {
    if (!ws || !buf || cap == 0) return 0;
    int r = WideCharToMultiByte(CP_UTF8, 0, ws, -1, buf, (int)cap, NULL, NULL);
    return (r > 0) ? (size_t)(r - 1) : 0;
}

static void json_escape_into(const char *src, char *dst, size_t cap, size_t *pos) {
    for (size_t i = 0; src[i] != '\0' && *pos + 2 < cap; i++) {
        char c = src[i];
        if (c == '\\' || c == '"') {
            dst[(*pos)++] = '\\';
            dst[(*pos)++] = c;
        } else {
            dst[(*pos)++] = c;
        }
    }
    if (*pos < cap) dst[*pos] = '\0';
}

int32_t liup_win_init_dpi(void) {
    HRESULT hr = SetProcessDpiAwareness(PROCESS_PER_MONITOR_DPI_AWARE);
    if (SUCCEEDED(hr) || hr == E_ACCESSDENIED) return 0;
    return -1;
}

typedef struct {
    char *buf;
    size_t cap;
    size_t pos;
    int count;
} MonitorAccum;

static BOOL CALLBACK enum_mon_proc(HMONITOR hmon, HDC hdc, LPRECT lprect, LPARAM lparam) {
    (void)hdc;
    (void)lprect;
    MonitorAccum *acc = (MonitorAccum *)lparam;
    MONITORINFOEXW mi;
    ZeroMemory(&mi, sizeof(mi));
    mi.cbSize = sizeof(mi);
    if (!GetMonitorInfoW(hmon, (LPMONITORINFO)&mi)) return TRUE;

    UINT dpi_x = 96, dpi_y = 96;
    if (FAILED(GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &dpi_x, &dpi_y))) {
        dpi_x = 96;
        dpi_y = 96;
    }
    char dev[256] = {0};
    char esc_dev[512] = {0};
    wide_to_utf8(mi.szDevice, dev, sizeof(dev));
    size_t ep = 0;
    json_escape_into(dev, esc_dev, sizeof(esc_dev), &ep);

    int is_primary = (mi.dwFlags & MONITORINFOF_PRIMARY) ? 1 : 0;
    double scale = (double)dpi_x / 96.0;
    int bw = (int)(mi.rcMonitor.right - mi.rcMonitor.left);
    int bh = (int)(mi.rcMonitor.bottom - mi.rcMonitor.top);
    int ww = (int)(mi.rcWork.right - mi.rcWork.left);
    int wh = (int)(mi.rcWork.bottom - mi.rcWork.top);

    int n = snprintf(
        acc->buf + acc->pos,
        acc->cap - acc->pos,
        "%s{\"index\":%d,\"id\":\"%s\",\"name\":\"%s\",\"isPrimary\":%s,"
        "\"bounds\":{\"x\":%ld,\"y\":%ld,\"width\":%d,\"height\":%d},"
        "\"workArea\":{\"x\":%ld,\"y\":%ld,\"width\":%d,\"height\":%d},"
        "\"dpiX\":%u,\"dpiY\":%u,\"scaleFactor\":%.4f}",
        (acc->count > 0 ? "," : ""),
        acc->count, esc_dev, esc_dev,
        (is_primary ? "true" : "false"),
        (long)mi.rcMonitor.left, (long)mi.rcMonitor.top, bw, bh,
        (long)mi.rcWork.left, (long)mi.rcWork.top, ww, wh,
        (unsigned)dpi_x, (unsigned)dpi_y, scale);
    if (n > 0 && acc->pos + (size_t)n < acc->cap) {
        acc->pos += (size_t)n;
        acc->count++;
    }
    return TRUE;
}

int64_t liup_win_list_monitors_json(uint8_t *out_ptr, size_t out_len) {
    if (!out_ptr || out_len < 4) return 0;
    liup_win_init_dpi();
    MonitorAccum acc = { (char *)out_ptr, out_len, 0, 0 };
    acc.buf[acc.pos++] = '[';
    EnumDisplayMonitors(NULL, NULL, enum_mon_proc, (LPARAM)&acc);
    if (acc.pos + 1 < acc.cap) {
        acc.buf[acc.pos++] = ']';
        acc.buf[acc.pos] = '\0';
    }
    return (int64_t)acc.pos;
}

typedef struct {
    DWORD shell_pid;
    HWND host;
    HWND def_view;
} WorkerSearch;

static BOOL CALLBACK enum_worker_proc(HWND hwnd, LPARAM lparam) {
    WorkerSearch *ws = (WorkerSearch *)lparam;
    DWORD pid = 0;
    GetWindowThreadProcessId(hwnd, &pid);
    if (pid != ws->shell_pid) return TRUE;
    wchar_t cls[64] = {0};
    GetClassNameW(hwnd, cls, 64);
    if (wcscmp(cls, L"WorkerW") != 0) return TRUE;
    HWND dv = FindWindowExW(hwnd, NULL, L"SHELLDLL_DefView", NULL);
    if (dv) {
        ws->def_view = dv;
        ws->host = GetAncestor(dv, GA_PARENT);
        if (!ws->host) ws->host = hwnd;
        return FALSE;
    }
    return TRUE;
}

int64_t liup_win_discover_desktop_host_json(uint8_t *out_ptr, size_t out_len) {
    HWND shell = GetShellWindow();
    HWND host = NULL;
    HWND dv = NULL;
    if (shell) {
        dv = FindWindowExW(shell, NULL, L"SHELLDLL_DefView", NULL);
        if (dv) {
            host = GetAncestor(dv, GA_PARENT);
            if (!host) host = shell;
        } else {
            DWORD spid = 0;
            GetWindowThreadProcessId(shell, &spid);
            WorkerSearch ws = { spid, NULL, NULL };
            EnumWindows(enum_worker_proc, (LPARAM)&ws);
            host = ws.host;
            dv = ws.def_view;
        }
    }
    char cls_utf8[128] = {0};
    const char *kind = "not_found";
    if (host && dv) {
        wchar_t cls[64] = {0};
        GetClassNameW(host, cls, 64);
        wide_to_utf8(cls, cls_utf8, sizeof(cls_utf8));
        kind = (wcscmp(cls, L"Progman") == 0) ? "progman" : "worker_w";
    }
    char json[512];
    snprintf(json, sizeof(json),
        "{\"kind\":\"%s\",\"hostHwnd\":\"0x%llX\",\"defViewHwnd\":\"0x%llX\",\"className\":\"%s\"}",
        kind, (unsigned long long)(uintptr_t)host, (unsigned long long)(uintptr_t)dv, cls_utf8);
    return copy_str(json, out_ptr, out_len);
}

int64_t liup_win_get_wallpaper_path(uint8_t *out_ptr, size_t out_len) {
    HRESULT co = CoInitializeEx(NULL, COINIT_MULTITHREADED);
    IDesktopWallpaper *wp = NULL;
    HRESULT hr = CoCreateInstance(&CLSID_DesktopWallpaper, NULL, CLSCTX_ALL,
                                  &IID_IDesktopWallpaper, (void **)&wp);
    int64_t ret = 0;
    if (SUCCEEDED(hr) && wp) {
        LPWSTR path = NULL;
        if (SUCCEEDED(IDesktopWallpaper_GetWallpaper(wp, NULL, &path)) && path) {
            char utf8[4096] = {0};
            size_t n = wide_to_utf8(path, utf8, sizeof(utf8));
            if (n > 0 && n <= out_len) {
                memcpy(out_ptr, utf8, n);
                ret = (int64_t)n;
            }
            CoTaskMemFree(path);
        }
        IDesktopWallpaper_Release(wp);
    }
    if (co == S_OK || co == S_FALSE) CoUninitialize();
    return ret;
}

int32_t liup_win_is_fullscreen(void) {
    QUERY_USER_NOTIFICATION_STATE st = QUNS_ACCEPTS_NOTIFICATIONS;
    if (FAILED(SHQueryUserNotificationState(&st))) return 0;
    if (st == QUNS_BUSY || st == QUNS_RUNNING_D3D_FULL_SCREEN || st == QUNS_PRESENTATION_MODE) {
        return 1;
    }
    return 0;
}

int64_t liup_win_autostart_get(uint8_t *out_ptr, size_t out_len) {
    HKEY hk = NULL;
    LONG err = RegOpenKeyExW(HKEY_CURRENT_USER,
                             L"Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                             0, KEY_QUERY_VALUE, &hk);
    if (err != ERROR_SUCCESS) return 0;
    wchar_t wbuf[1024] = {0};
    DWORD cb = sizeof(wbuf);
    DWORD type = 0;
    err = RegQueryValueExW(hk, L"LightItUp", NULL, &type, (LPBYTE)wbuf, &cb);
    RegCloseKey(hk);
    if (err != ERROR_SUCCESS) return 0;
    char utf8[2048] = {0};
    size_t n = wide_to_utf8(wbuf, utf8, sizeof(utf8));
    if (n > out_len) n = out_len;
    memcpy(out_ptr, utf8, n);
    return (int64_t)n;
}

int32_t liup_win_autostart_set(const uint8_t *cmd_ptr, size_t cmd_len) {
    if (!cmd_ptr || cmd_len == 0) return -1;
    char utf8[2048] = {0};
    if (cmd_len >= sizeof(utf8)) return -1;
    memcpy(utf8, cmd_ptr, cmd_len);
    wchar_t wbuf[1024] = {0};
    int wlen = MultiByteToWideChar(CP_UTF8, 0, utf8, -1, wbuf, 1024);
    if (wlen <= 0) return -1;
    HKEY hk = NULL;
    LONG err = RegCreateKeyExW(HKEY_CURRENT_USER,
                               L"Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                               0, NULL, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, NULL, &hk, NULL);
    if (err != ERROR_SUCCESS) return (int32_t)err;
    err = RegSetValueExW(hk, L"LightItUp", 0, REG_SZ,
                         (const BYTE *)wbuf, (DWORD)(wlen * sizeof(wchar_t)));
    RegCloseKey(hk);
    return (int32_t)err;
}

int32_t liup_win_autostart_delete(void) {
    HKEY hk = NULL;
    LONG err = RegOpenKeyExW(HKEY_CURRENT_USER,
                             L"Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                             0, KEY_SET_VALUE, &hk);
    if (err == ERROR_FILE_NOT_FOUND) return 2;
    if (err != ERROR_SUCCESS) return (int32_t)err;
    err = RegDeleteValueW(hk, L"LightItUp");
    RegCloseKey(hk);
    if (err == ERROR_FILE_NOT_FOUND) return 2;
    return (int32_t)err;
}

#endif
