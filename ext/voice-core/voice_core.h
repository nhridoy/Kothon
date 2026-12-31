/*
 * voice_core.h - C ABI for KotoVox voice-core (Android JNI & iOS Keyboard Extension)
 *
 * Every function returning `char *` returns a UTF-8 JSON string owned by the caller.
 * Release it with `voice_core_string_free`.
 *
 * Successful responses use:  {"ok": true,  "data": <payload>}
 * Error responses use:       {"ok": false, "error": {"code": "...", "message": "..."}}
 *
 * No function may panic across the FFI boundary.
 */
#ifndef VOICE_CORE_H
#define VOICE_CORE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/** Frees a UTF-8 string returned by any voice_core_* function. Safe on NULL. */
void voice_core_string_free(char *ptr);

/** Optional override for the persistent app data directory (e.g. iOS APP_GROUP container). */
char *voice_core_set_data_dir(const char *path_utf8);

/** Returns {"microphone": bool, "accessibility": bool}. */
char *voice_core_get_permissions(void);

/** Requests OS microphone/accessibility permissions where supported. */
char *voice_core_request_permissions(void);

/** Lists all catalog models with download/active/lock status. */
char *voice_core_list_models(void);

/** Downloads, verifies SHA-256, decompresses, and atomically installs a model pack by id. */
char *voice_core_download_model(const char *id_utf8);

/** Deletes a downloaded model pack by id. */
char *voice_core_delete_model(const char *id_utf8);

/** Sets the active model id (must be downloaded and entitled). */
char *voice_core_set_active_model(const char *id_utf8);

/** Starts in-memory 16 kHz mono audio capture for dictation. */
char *voice_core_start_dictation(void);

/** Stops capture, runs TinyASR transcription, zeroes audio memory, returns {"text": str, "duration_ms": u64}. */
char *voice_core_stop_dictation(void);

/** Cancels active capture and immediately zeroes the in-memory audio buffer. */
char *voice_core_cancel_dictation(void);

/** Injects text via Unicode events or clipboard fallback. Returns {"method": "unicode"|"clipboard"}. */
char *voice_core_inject_text(const char *text_utf8, int allow_clipboard_fallback);

/** Returns {"tier": "free"|"pro", "free_model_id": str|null, "expires_at": str|null}. */
char *voice_core_get_entitlement(void);

/** Verifies an offline Ed25519 license token, stores it in OS secure storage, returns Entitlement. */
char *voice_core_activate_license(const char *token_utf8);

/** Transcribes caller-supplied 16 kHz mono PCM f32 samples directly (useful for iOS/Android audio engines). */
char *voice_core_transcribe_pcm(const float *pcm, size_t len);

#ifdef __cplusplus
}
#endif

#endif /* VOICE_CORE_H */
