#ifndef SUBCORE_H
#define SUBCORE_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/** Opaque handle representing a stateful multi-document subtitle session. */
typedef struct SubcoreSession SubcoreSession;

/** Returns static NUL-terminated engine version (do NOT free). */
const char *subcore_version(void);

/** Frees a UTF-8 string returned by any subcore_* function (NULL-safe). */
void subcore_string_free(char *ptr);

/** Returns and clears the thread-local last error string (or NULL). Free with subcore_string_free. */
char *subcore_last_error(void);

/** Creates a new stateful multi-document session. Free with subcore_session_free. */
SubcoreSession *subcore_session_new(void);

/** Destroys a session created by subcore_session_new (NULL-safe). */
void subcore_session_free(SubcoreSession *session);

/**
 * Dispatches a JSON-RPC 2.0 request string against `session`.
 * Returns a heap-allocated JSON-RPC 2.0 response string (free with subcore_string_free),
 * or NULL on invalid pointer/UTF-8 error (check subcore_last_error).
 */
char *subcore_session_rpc(SubcoreSession *session, const char *req_json);

/** Executes a stateless one-shot JSON-RPC 2.0 request (free with subcore_string_free). */
char *subcore_rpc_stateless(const char *req_json);

/**
 * Convenience helper: auto-detects `input` text and converts it to `target_format`
 * (e.g. "vtt", "ass", "ttml"). Pass fps_num=0 or fps_den=0 for default frame rate.
 * Returns NULL on error (check subcore_last_error).
 */
char *subcore_convert_text(
    const char *input,
    const char *target_format,
    uint64_t fps_num,
    uint64_t fps_den
);

#ifdef __cplusplus
}
#endif

#endif /* SUBCORE_H */
