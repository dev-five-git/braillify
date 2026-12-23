#ifndef BRAILLIFY_H
#define BRAILLIFY_H

#include <stddef.h>
#include <stdint.h>

#if defined(_WIN32) && defined(BRAILLIFY_SHARED)
#  if defined(BRAILLIFY_BUILD)
#    define BRAILLIFY_API __declspec(dllexport)
#  else
#    define BRAILLIFY_API __declspec(dllimport)
#  endif
#else
#  define BRAILLIFY_API
#endif

#ifdef __cplusplus
extern "C" {
#endif

/*
 * All input strings must be NUL-terminated UTF-8. Returned pointers are owned
 * by the caller and must be released with the matching function below.
 * On failure, encoding functions return NULL and braillify_last_error()
 * returns a newly allocated description for the calling thread.
 */

BRAILLIFY_API uint8_t *braillify_encode(const char *text, size_t *out_len);
BRAILLIFY_API char *braillify_encode_unicode(const char *text);
BRAILLIFY_API char *braillify_encode_braille_font(const char *text);
BRAILLIFY_API char *braillify_last_error(void);

/*
 * The same conversions with the text read in a named context ("science",
 * "math", "korean", ...) for input whose print shape alone does not decide
 * the rule. An unknown context is an error.
 */
BRAILLIFY_API uint8_t *braillify_encode_in_context(const char *text, const char *context,
                                                   size_t *out_len);
BRAILLIFY_API char *braillify_encode_unicode_in_context(const char *text, const char *context);
BRAILLIFY_API char *braillify_encode_braille_font_in_context(const char *text,
                                                             const char *context);

/*
 * Language plugins. A language other than Korean ("ko", built in) is written
 * by a callback registered under its BCP 47 tag, such as "ja" or "vi".
 *
 * The callback receives the text and writes Unicode braille patterns
 * (U+2800-U+28FF, "\n" for a line break) with braillify_plugin_output_set(),
 * then returns 0. To fail it returns nonzero, optionally after
 * braillify_plugin_output_fail(). `text` and `output` are valid only during
 * the call. The callback and user_data must stay valid until the language is
 * unregistered and be usable from any thread that encodes.
 */
typedef struct BraillifyPluginOutput BraillifyPluginOutput;
typedef int (*braillify_plugin_encode)(const char *text, void *user_data,
                                       BraillifyPluginOutput *output);

BRAILLIFY_API int braillify_plugin_output_set(BraillifyPluginOutput *output, const char *braille);
BRAILLIFY_API int braillify_plugin_output_fail(BraillifyPluginOutput *output, const char *message);

/* 0 on success, -1 on failure (see braillify_last_error). */
BRAILLIFY_API int braillify_plugin_register(const char *language, braillify_plugin_encode encode,
                                            void *user_data);
/* 1 when a plugin was removed, 0 when there was none, -1 on failure. */
BRAILLIFY_API int braillify_plugin_unregister(const char *language);
/* 1 when the language can be encoded, 0 when not, -1 on failure. */
BRAILLIFY_API int braillify_language_supported(const char *language);

/*
 * Encoding in a named language. The cell form fails for a text with an
 * eight-dot cell; the Unicode form holds every braille pattern.
 */
BRAILLIFY_API uint8_t *braillify_encode_language(const char *language, const char *text,
                                                 size_t *out_len);
BRAILLIFY_API char *braillify_encode_language_unicode(const char *language, const char *text);

BRAILLIFY_API void braillify_bytes_free(uint8_t *bytes, size_t len);
BRAILLIFY_API void braillify_string_free(char *value);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* BRAILLIFY_H */

