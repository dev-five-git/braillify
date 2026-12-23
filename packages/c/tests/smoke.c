#include "braillify.h"

#include <stdio.h>

static int print_or_fail(char *braille) {
    if (braille == NULL) {
        char *error = braillify_last_error();
        fprintf(stderr, "braillify: %s\n", error != NULL ? error : "unknown error");
        braillify_string_free(error);
        return 1;
    }

    puts(braille);
    braillify_string_free(braille);
    return 0;
}

/* A plugin for a made-up language: every text is one full cell. */
static int full_cell(const char *text, void *user_data, BraillifyPluginOutput *output) {
    (void)text;
    return braillify_plugin_output_set(output, (const char *)user_data);
}

int main(void) {
    static char cell[] = "\xE2\xA0\xBF";

    if (print_or_fail(braillify_encode_unicode("안녕하세요")) != 0) {
        return 1;
    }
    if (print_or_fail(braillify_encode_unicode_in_context("pOH", "science")) != 0) {
        return 1;
    }
    if (braillify_plugin_register("x-smoke", full_cell, cell) != 0) {
        return 1;
    }
    if (print_or_fail(braillify_encode_language_unicode("x-smoke", "abc")) != 0) {
        return 1;
    }
    return braillify_plugin_unregister("x-smoke") == 1 ? 0 : 1;
}
