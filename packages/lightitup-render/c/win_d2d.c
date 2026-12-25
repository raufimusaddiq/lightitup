#include "win_render.h"

#ifdef _WIN32
#include <windows.h>
#include <dxgi1_2.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int64_t copy_str_out(const char *s, uint8_t *out_ptr, size_t out_cap) {
    size_t len = strlen(s);
    if (len > out_cap) return -2;
    if (len > 0 && out_ptr) memcpy(out_ptr, s, len);
    return (int64_t)len;
}

static wchar_t *utf8_to_wide(const uint8_t *ptr, size_t len) {
    int n = MultiByteToWideChar(CP_UTF8, 0, (const char *)ptr, (int)len, NULL, 0);
    if (n <= 0) return NULL;
    wchar_t *w = (wchar_t *)malloc((size_t)(n + 1) * sizeof(wchar_t));
    if (!w) return NULL;
    MultiByteToWideChar(CP_UTF8, 0, (const char *)ptr, (int)len, w, n);
    w[n] = L'\0';
    return w;
}

static int64_t wide_to_utf8_out(const wchar_t *w, uint8_t *out_ptr, size_t out_cap) {
    if (wcsncmp(w, L"\\\\?\\", 4) == 0 && wcsncmp(w + 4, L"UNC\\", 4) != 0) {
        w += 4;
    }
    int n = WideCharToMultiByte(CP_UTF8, 0, w, -1, NULL, 0, NULL, NULL);
    if (n <= 1) return -1;
    size_t needed = (size_t)(n - 1);
    if (needed > out_cap) return -2;
    WideCharToMultiByte(CP_UTF8, 0, w, -1, (char *)out_ptr, (int)needed, NULL, NULL);
    return (int64_t)needed;
}

static int64_t canonical_win_path(const uint8_t *path_ptr, size_t path_len, int want_dir, uint8_t *out_ptr, size_t out_cap) {
    wchar_t *w = utf8_to_wide(path_ptr, path_len);
    if (!w) return -1;
    DWORD flags = want_dir ? FILE_FLAG_BACKUP_SEMANTICS : FILE_ATTRIBUTE_NORMAL;
    HANDLE h = CreateFileW(w, 0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL, OPEN_EXISTING, flags, NULL);
    free(w);
    if (h == INVALID_HANDLE_VALUE) return -1;
    BY_HANDLE_FILE_INFORMATION info;
    int ok_info = GetFileInformationByHandle(h, &info);
    if (!ok_info) { CloseHandle(h); return -1; }
    int is_dir = (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0;
    if (want_dir && !is_dir) { CloseHandle(h); return -3; }
    if (!want_dir && is_dir) { CloseHandle(h); return -3; }
    wchar_t final_buf[MAX_PATH * 4];
    DWORD len = GetFinalPathNameByHandleW(h, final_buf, (DWORD)(sizeof(final_buf) / sizeof(wchar_t)), FILE_NAME_NORMALIZED);
    CloseHandle(h);
    if (len == 0 || len >= MAX_PATH * 4) return -1;
    return wide_to_utf8_out(final_buf, out_ptr, out_cap);
}

int64_t liup_render_canonical_file(const uint8_t *path_ptr, size_t path_len, uint8_t *out_ptr, size_t out_cap) {
    return canonical_win_path(path_ptr, path_len, 0, out_ptr, out_cap);
}

int64_t liup_render_canonical_dir(const uint8_t *path_ptr, size_t path_len, uint8_t *out_ptr, size_t out_cap) {
    return canonical_win_path(path_ptr, path_len, 1, out_ptr, out_cap);
}

int64_t liup_render_probe_gpu(uint8_t *out_ptr, size_t out_cap) {
    IDXGIFactory1 *factory = NULL;
    char json[512];
    if (SUCCEEDED(CreateDXGIFactory1(&IID_IDXGIFactory1, (void **)&factory)) && factory) {
        IDXGIAdapter1 *adapter = NULL;
        if (SUCCEEDED(IDXGIFactory1_EnumAdapters1(factory, 0, &adapter)) && adapter) {
            DXGI_ADAPTER_DESC1 desc;
            if (SUCCEEDED(IDXGIAdapter1_GetDesc1(adapter, &desc))) {
                char name[256];
                WideCharToMultiByte(CP_UTF8, 0, desc.Description, -1, name, sizeof(name), NULL, NULL);
                int warp = (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE) != 0;
                snprintf(json, sizeof(json), "{\"available\":true,\"backend\":\"d2d-dxgi-software-3d\",\"adapter\":\"%s\",\"warp\":%s}", name, warp ? "true" : "false");
                IDXGIAdapter1_Release(adapter);
                IDXGIFactory1_Release(factory);
                return copy_str_out(json, out_ptr, out_cap);
            }
            IDXGIAdapter1_Release(adapter);
        }
        IDXGIFactory1_Release(factory);
    }
    return copy_str_out("{\"available\":true,\"backend\":\"blood-software-2d-3d\",\"adapter\":\"gdi-fallback\",\"warp\":true}", out_ptr, out_cap);
}

int32_t liup_render_present_rgba(uint64_t hwnd, const uint8_t *rgba_ptr, size_t rgba_len, uint32_t width, uint32_t height, float corner_radius) {
    (void)corner_radius;
    HWND win = (HWND)(uintptr_t)hwnd;
    if (!win || !rgba_ptr || width == 0 || height == 0) return -1;
    if (rgba_len < (size_t)width * (size_t)height * 4) return -2;

    size_t count = (size_t)width * (size_t)height;
    uint8_t *bgra = (uint8_t *)malloc(count * 4);
    if (!bgra) return -3;
    for (size_t i = 0; i < count; i++) {
        uint8_t r = rgba_ptr[i * 4 + 0];
        uint8_t g = rgba_ptr[i * 4 + 1];
        uint8_t b = rgba_ptr[i * 4 + 2];
        uint8_t a = rgba_ptr[i * 4 + 3];
        /* Premultiply BGRA for UpdateLayeredWindow ULW_ALPHA */
        bgra[i * 4 + 0] = (uint8_t)(((uint32_t)b * (uint32_t)a + 127u) / 255u);
        bgra[i * 4 + 1] = (uint8_t)(((uint32_t)g * (uint32_t)a + 127u) / 255u);
        bgra[i * 4 + 2] = (uint8_t)(((uint32_t)r * (uint32_t)a + 127u) / 255u);
        bgra[i * 4 + 3] = a;
    }

    HDC screen = GetDC(NULL);
    HDC mem = CreateCompatibleDC(screen);
    BITMAPINFO bi;
    memset(&bi, 0, sizeof(bi));
    bi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bi.bmiHeader.biWidth = (LONG)width;
    bi.bmiHeader.biHeight = -(LONG)height;
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB;

    void *bits = NULL;
    HBITMAP bmp = CreateDIBSection(screen, &bi, DIB_RGB_COLORS, &bits, NULL, 0);
    if (!bmp || !bits) {
        free(bgra);
        DeleteDC(mem);
        ReleaseDC(NULL, screen);
        return -4;
    }
    memcpy(bits, bgra, count * 4);
    free(bgra);
    HGDIOBJ old = SelectObject(mem, bmp);

    SIZE sz = { (LONG)width, (LONG)height };
    POINT src = { 0, 0 };
    BLENDFUNCTION bf = { AC_SRC_OVER, 0, 255, AC_SRC_ALPHA };
    BOOL ok = UpdateLayeredWindow(win, screen, NULL, &sz, mem, &src, 0, &bf, ULW_ALPHA);

    SelectObject(mem, old);
    DeleteObject(bmp);
    DeleteDC(mem);
    ReleaseDC(NULL, screen);
    return ok ? 0 : -5;
}
#endif
