#ifndef VEIL_CORE_H
#define VEIL_CORE_H

#include <stdbool.h>
#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct VeilHandle VeilHandle;

/* Lifecycle */
VeilHandle *veil_create(void);
void veil_destroy(VeilHandle *handle);

/* Config JSON read/write (caller must free returned strings via veil_string_free) */
char *veil_get_config_json(VeilHandle *handle);
bool veil_set_config_json(VeilHandle *handle, const char *json);
char *veil_get_runtime_path(VeilHandle *handle);
char *veil_get_config_path(VeilHandle *handle);

/* Veil active state */
bool veil_is_active(VeilHandle *handle);
void veil_set_active(VeilHandle *handle, bool active);

/* Runtime state export for Agent / ScreenCaptureKit SCContentFilter exclusion */
bool veil_write_runtime_state(
    VeilHandle *handle,
    bool active,
    const char *mode_name,
    const uint32_t *display_ids,
    size_t display_count,
    const uint32_t *overlay_window_ids,
    size_t window_count
);

/* Crash recovery tracking for hardware Gamma / DDC restoration */
bool veil_has_pending_recovery(VeilHandle *handle);
bool veil_mark_recovery_active(
    VeilHandle *handle,
    const uint32_t *display_ids,
    size_t display_count
);
bool veil_clear_recovery(VeilHandle *handle);

/* Emergency triple-Esc detector: returns true when triggered */
bool veil_register_escape_press(VeilHandle *handle, uint64_t timestamp_ms);
void veil_reset_escape_counter(VeilHandle *handle);

/* String deallocation */
void veil_string_free(char *ptr);

#ifdef __cplusplus
}
#endif

#endif /* VEIL_CORE_H */
