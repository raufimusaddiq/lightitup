#ifndef LIGHTITUP_WIN_HOST_H
#define LIGHTITUP_WIN_HOST_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

int32_t liup_win_init_dpi(void);
int64_t liup_win_list_monitors_json(uint8_t *out_ptr, size_t out_len);
int64_t liup_win_discover_desktop_host_json(uint8_t *out_ptr, size_t out_len);
int64_t liup_win_get_wallpaper_path(uint8_t *out_ptr, size_t out_len);
int32_t liup_win_is_fullscreen(void);
int64_t liup_win_autostart_get(uint8_t *out_ptr, size_t out_len);
int32_t liup_win_autostart_set(const uint8_t *cmd_ptr, size_t cmd_len);
int32_t liup_win_autostart_delete(void);

#ifdef __cplusplus
}
#endif

#endif
