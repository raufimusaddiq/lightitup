#define _POSIX_C_SOURCE 200809L
#define _XOPEN_SOURCE 700

#include "win_render.h"

#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>

static int64_t copy_str_out(const char *s, uint8_t *out_ptr, size_t out_cap) {
    size_t len = strlen(s);
    if (len > out_cap) return -2;
    if (len > 0 && out_ptr) memcpy(out_ptr, s, len);
    return (int64_t)len;
}

static char *dup_cstr(const uint8_t *ptr, size_t len) {
    if (len > 4096) return NULL;
    char *buf = (char *)malloc(len + 1);
    if (!buf) return NULL;
    if (len > 0 && ptr) memcpy(buf, ptr, len);
    buf[len] = '\0';
    return buf;
}

int64_t liup_render_canonical_file(const uint8_t *path_ptr, size_t path_len, uint8_t *out_ptr, size_t out_cap) {
    char *in = dup_cstr(path_ptr, path_len);
    if (!in) return -1;
    char resolved[PATH_MAX];
    char *ok = realpath(in, resolved);
    free(in);
    if (!ok) return -1;
    struct stat st;
    if (stat(resolved, &st) != 0 || !S_ISREG(st.st_mode)) return -3;
    return copy_str_out(resolved, out_ptr, out_cap);
}

int64_t liup_render_canonical_dir(const uint8_t *path_ptr, size_t path_len, uint8_t *out_ptr, size_t out_cap) {
    char *in = dup_cstr(path_ptr, path_len);
    if (!in) return -1;
    char resolved[PATH_MAX];
    char *ok = realpath(in, resolved);
    free(in);
    if (!ok) return -1;
    struct stat st;
    if (stat(resolved, &st) != 0 || !S_ISDIR(st.st_mode)) return -3;
    return copy_str_out(resolved, out_ptr, out_cap);
}

int64_t liup_render_probe_gpu(uint8_t *out_ptr, size_t out_cap) {
    const char *json = "{\"available\":true,\"backend\":\"blood-software-2d-3d\",\"adapter\":\"headless-cpu\",\"warp\":false}";
    return copy_str_out(json, out_ptr, out_cap);
}

int32_t liup_render_present_rgba(uint64_t hwnd, const uint8_t *rgba_ptr, size_t rgba_len, uint32_t width, uint32_t height, float corner_radius) {
    (void)hwnd;
    (void)rgba_ptr;
    (void)rgba_len;
    (void)width;
    (void)height;
    (void)corner_radius;
    return 0;
}
