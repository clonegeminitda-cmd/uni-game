#ifndef VIETIME_FFI_H
#define VIETIME_FFI_H

#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct VietImeHandle VietImeHandle;

/* Action codes returned by vietime_process_key */
#define VIETIME_ACTION_PASSTHROUGH 0
#define VIETIME_ACTION_SWALLOW     1
#define VIETIME_ACTION_REPLAY_TAP  2
#define VIETIME_ACTION_REPLACE     3

/* Status codes */
#define VIETIME_STATUS_VIETNAMESE  0
#define VIETIME_STATUS_ENGLISH     1
#define VIETIME_STATUS_GAME_PAUSED 2
#define VIETIME_STATUS_INGAME_CHAT 3

typedef struct {
    int32_t action;
    uint32_t backspaces;
    int32_t status;
    int32_t status_changed;
    size_t text_len;
    size_t preedit_len;
} VietImeResult;

VietImeHandle* vietime_create(const char* config_path_utf8);
void vietime_destroy(VietImeHandle* handle);
void vietime_reset_word(VietImeHandle* handle);
void vietime_on_focus_change(VietImeHandle* handle);
int32_t vietime_toggle_vietnamese(VietImeHandle* handle);
int32_t vietime_get_status(const VietImeHandle* handle);

/**
 * Process a key event using X11 KeySym (keysym) or Unicode char.
 * Writes UTF-8 replacement text into `out_text` and preedit into `out_preedit`.
 */
VietImeResult vietime_process_xkeysym(
    VietImeHandle* handle,
    uint32_t keysym,
    int32_t pressed,
    int32_t repeat,
    uint32_t mod_mask,
    uint64_t timestamp_ms,
    int32_t text_focused,
    char* out_text,
    size_t out_text_cap,
    char* out_preedit,
    size_t out_preedit_cap
);

int32_t vietime_timer_tick(VietImeHandle* handle, uint64_t now_ms, int32_t text_focused);

#ifdef __cplusplus
}
#endif

#endif /* VIETIME_FFI_H */
