#ifndef LIGHTITUP_WIN_RENDER_H
#define LIGHTITUP_WIN_RENDER_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Returns length written (>= 0) or negative errno on error. Resolves symlinks/junctions and checks regular file. */
int64_t liup_render_canonical_file(const uint8_t *path_ptr, size_t path_len, uint8_t *out_ptr, size_t out_cap);
/* Resolves canonical directory path (returns length >= 0 or negative error). */
int64_t liup_render_canonical_dir(const uint8_t *path_ptr, size_t path_len, uint8_t *out_ptr, size_t out_cap);
/* Probes native GPU / Direct2D / D3D12 adapter availability into JSON buffer. */
int64_t liup_render_probe_gpu(uint8_t *out_ptr, size_t out_cap);
/* Presents an RGBA8 framebuffer to a native window handle (no-op on headless POSIX). */
int32_t liup_render_present_rgba(uint64_t hwnd, const uint8_t *rgba_ptr, size_t rgba_len, uint32_t width, uint32_t height, float corner_radius);

#ifdef __cplusplus
}
#endif

#endif
