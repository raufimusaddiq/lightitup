#include "win_host.h"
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

int32_t liup_win_init_dpi(void) {
    return 0;
}

int64_t liup_win_list_monitors_json(uint8_t *out_ptr, size_t out_len) {
    const char *json =
        "[{\"index\":0,\"id\":\"HEADLESS-1\",\"name\":\"Primary Display\","
        "\"isPrimary\":true,\"bounds\":{\"x\":0,\"y\":0,\"width\":1920,\"height\":1080},"
        "\"workArea\":{\"x\":0,\"y\":0,\"width\":1920,\"height\":1040},"
        "\"dpiX\":96,\"dpiY\":96,\"scaleFactor\":1.0}]";
    return copy_str(json, out_ptr, out_len);
}

int64_t liup_win_discover_desktop_host_json(uint8_t *out_ptr, size_t out_len) {
    const char *json =
        "{\"kind\":\"not_found\",\"hostHwnd\":\"0x0\",\"defViewHwnd\":\"0x0\",\"className\":\"\"}";
    return copy_str(json, out_ptr, out_len);
}

int64_t liup_win_get_wallpaper_path(uint8_t *out_ptr, size_t out_len) {
    const char *wp = getenv("LIGHTITUP_WALLPAPER");
    if (!wp || wp[0] == '\0') return 0;
    return copy_str(wp, out_ptr, out_len);
}

int32_t liup_win_is_fullscreen(void) {
    return 0;
}

int64_t liup_win_autostart_get(uint8_t *out_ptr, size_t out_len) {
    (void)out_ptr;
    (void)out_len;
    return 0;
}

int32_t liup_win_autostart_set(const uint8_t *cmd_ptr, size_t cmd_len) {
    (void)cmd_ptr;
    (void)cmd_len;
    return -1;
}

int32_t liup_win_autostart_delete(void) {
    return 2;
}
