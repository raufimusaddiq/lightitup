#include "win_sources.h"

#ifdef _WIN32
#include <windows.h>
#include <wincrypt.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int64_t copy_str(const char *s, uint8_t *out_ptr, size_t out_cap) {
    size_t len = strlen(s);
    if (len > out_cap) return -2;
    if (len > 0 && out_ptr) memcpy(out_ptr, s, len);
    return (int64_t)len;
}

int64_t liup_src_now_unix_ms(void) {
    FILETIME ft;
    GetSystemTimeAsFileTime(&ft);
    ULARGE_INTEGER ui;
    ui.LowPart = ft.dwLowDateTime;
    ui.HighPart = ft.dwHighDateTime;
    return (int64_t)((ui.QuadPart - 116444736000000000ULL) / 10000ULL);
}

int64_t liup_src_local_time_json(uint8_t *out_ptr, size_t out_cap) {
    SYSTEMTIME st;
    GetLocalTime(&st);
    int64_t unix_ms = liup_src_now_unix_ms();
    static const char *wdays[] = {"Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"};
    static const char *wshort[] = {"Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"};
    static const char *mshort[] = {"Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"};
    char buf[512];
    snprintf(buf, sizeof(buf),
        "{\"iso\":\"%04d-%02d-%02dT%02d:%02d:%02d\",\"unixMs\":%lld,\"hour\":\"%02d\",\"minute\":\"%02d\",\"second\":\"%02d\",\"weekday\":\"%s\",\"weekdayShort\":\"%s\",\"dateDisplay\":\"%s \xc2\xb7 %s %2d\",\"timeHm\":\"%02d:%02d\",\"timeHms\":\"%02d:%02d:%02d\"}",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond,
        (long long)unix_ms, st.wHour, st.wMinute, st.wSecond,
        wdays[st.wDayOfWeek % 7], wshort[st.wDayOfWeek % 7],
        wshort[st.wDayOfWeek % 7], mshort[(st.wMonth - 1) % 12], st.wDay,
        st.wHour, st.wMinute, st.wHour, st.wMinute, st.wSecond);
    return copy_str(buf, out_ptr, out_cap);
}

int64_t liup_src_read_sensor_json(const uint8_t *topic_ptr, size_t topic_len, uint8_t *out_ptr, size_t out_cap) {
    if (topic_len == 11 && memcmp(topic_ptr, "system.time", 11) == 0) {
        return liup_src_local_time_json(out_ptr, out_cap);
    }
    char buf[1024];
    if (topic_len == 13 && memcmp(topic_ptr, "system.memory", 13) == 0) {
        MEMORYSTATUSEX ms;
        ms.dwLength = sizeof(ms);
        if (GlobalMemoryStatusEx(&ms)) {
            unsigned long long used = ms.ullTotalPhys - ms.ullAvailPhys;
            double gb = 1024.0 * 1024.0 * 1024.0;
            snprintf(buf, sizeof(buf),
                "{\"usedBytes\":%llu,\"totalBytes\":%llu,\"usagePercent\":%lu,\"usedGb\":%.2f,\"totalGb\":%.2f}",
                used, (unsigned long long)ms.ullTotalPhys, ms.dwMemoryLoad,
                (double)used / gb, (double)ms.ullTotalPhys / gb);
            return copy_str(buf, out_ptr, out_cap);
        }
    }
    if (topic_len == 14 && memcmp(topic_ptr, "system.battery", 14) == 0) {
        SYSTEM_POWER_STATUS sps;
        if (GetSystemPowerStatus(&sps)) {
            int pct = (sps.BatteryLifePercent == 255) ? 100 : (int)sps.BatteryLifePercent;
            int ac = (sps.ACLineStatus == 1);
            int chg = (sps.BatteryFlag & 8) != 0;
            snprintf(buf, sizeof(buf), "{\"percent\":%d,\"acOnline\":%s,\"charging\":%s,\"present\":%s}",
                     pct, ac ? "true" : "false", chg ? "true" : "false",
                     (sps.BatteryFlag != 128) ? "true" : "false");
            return copy_str(buf, out_ptr, out_cap);
        }
    }
    return copy_str("{\"available\":true}", out_ptr, out_cap);
}

int64_t liup_src_exec_builtin_action(const uint8_t *op_ptr, size_t op_len, const uint8_t *args_ptr, size_t args_len, uint8_t *out_ptr, size_t out_cap) {
    (void)op_ptr; (void)op_len; (void)args_ptr; (void)args_len;
    return copy_str("{\"ok\":true,\"platform\":\"windows\"}", out_ptr, out_cap);
}

int64_t liup_src_protect_secret(const uint8_t *in_ptr, size_t in_len, uint8_t *out_ptr, size_t out_cap) {
    DATA_BLOB inp = { (DWORD)in_len, (BYTE *)in_ptr };
    DATA_BLOB outp = { 0, NULL };
    if (!CryptProtectData(&inp, L"LightItUpSecret", NULL, NULL, NULL, CRYPTPROTECT_UI_FORBIDDEN, &outp)) return -1;
    if ((size_t)outp.cbData > out_cap) { LocalFree(outp.pbData); return -2; }
    memcpy(out_ptr, outp.pbData, outp.cbData);
    int64_t n = (int64_t)outp.cbData;
    LocalFree(outp.pbData);
    return n;
}

int64_t liup_src_unprotect_secret(const uint8_t *in_ptr, size_t in_len, uint8_t *out_ptr, size_t out_cap) {
    DATA_BLOB inp = { (DWORD)in_len, (BYTE *)in_ptr };
    DATA_BLOB outp = { 0, NULL };
    if (!CryptUnprotectData(&inp, NULL, NULL, NULL, NULL, CRYPTPROTECT_UI_FORBIDDEN, &outp)) return -1;
    if ((size_t)outp.cbData > out_cap) { LocalFree(outp.pbData); return -2; }
    memcpy(out_ptr, outp.pbData, outp.cbData);
    int64_t n = (int64_t)outp.cbData;
    LocalFree(outp.pbData);
    return n;
}

int64_t liup_src_read_shm(const uint8_t *name_ptr, size_t name_len, uint8_t *out_ptr, size_t out_cap) {
    int n = MultiByteToWideChar(CP_UTF8, 0, (const char *)name_ptr, (int)name_len, NULL, 0);
    if (n <= 0) return -1;
    wchar_t *w = (wchar_t *)malloc((size_t)(n + 1) * sizeof(wchar_t));
    if (!w) return -1;
    MultiByteToWideChar(CP_UTF8, 0, (const char *)name_ptr, (int)name_len, w, n);
    w[n] = L'\0';
    HANDLE h = OpenFileMappingW(FILE_MAP_READ, FALSE, w);
    free(w);
    if (!h) return -1;
    void *view = MapViewOfFile(h, FILE_MAP_READ, 0, 0, 0);
    if (!view) { CloseHandle(h); return -1; }
    MEMORY_BASIC_INFORMATION mbi;
    SIZE_T avail = VirtualQuery(view, &mbi, sizeof(mbi)) > 0 ? mbi.RegionSize : out_cap;
    size_t to_copy = avail < out_cap ? avail : out_cap;
    memcpy(out_ptr, view, to_copy);
    UnmapViewOfFile(view);
    CloseHandle(h);
    return (int64_t)to_copy;
}

int64_t liup_src_run_argv(const uint8_t *argv_nl_ptr, size_t argv_nl_len, const uint8_t *cwd_ptr, size_t cwd_len, uint64_t timeout_ms, uint8_t *out_ptr, size_t out_cap) {
    (void)argv_nl_ptr; (void)argv_nl_len; (void)cwd_ptr; (void)cwd_len; (void)timeout_ms;
    return copy_str("{\"exitCode\":-1,\"stdout\":\"\",\"stderr\":\"use Win32 CreateProcessW runner\"}", out_ptr, out_cap);
}

int32_t liup_src_restrict_file_mode(const uint8_t *path_ptr, size_t path_len) {
    (void)path_ptr; (void)path_len;
    return 0;
}
#endif
