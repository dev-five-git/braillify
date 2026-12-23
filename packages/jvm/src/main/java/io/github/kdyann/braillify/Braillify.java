package io.github.kdyann.braillify;

import java.util.Objects;
import java.util.function.Function;

/** Korean text-to-braille conversion backed by the braillify Rust engine. */
public final class Braillify {
    private Braillify() {
    }

    /**
     * Converts text to braille cell values (0 through 255).
     *
     * @param text text to convert
     * @return one byte per braille cell
     * @throws NullPointerException if {@code text} is {@code null}
     * @throws BraillifyException if the core cannot convert the input
     */
    public static byte[] encode(String text) {
        Objects.requireNonNull(text, "text must not be null");
        NativeLibraryLoader.ensureLoaded();
        return encodeNative(text);
    }

    /**
     * Converts text to Unicode braille characters (U+2800 through U+28FF).
     *
     * @param text text to convert
     * @return Unicode braille text
     * @throws NullPointerException if {@code text} is {@code null}
     * @throws BraillifyException if the core cannot convert the input
     */
    public static String encodeToUnicode(String text) {
        Objects.requireNonNull(text, "text must not be null");
        NativeLibraryLoader.ensureLoaded();
        return translateToUnicodeNative(text);
    }

    /**
     * Former name of {@link #encodeToUnicode(String)}.
     *
     * @param text text to convert
     * @return Unicode braille text
     * @deprecated use {@link #encodeToUnicode(String)}
     */
    @Deprecated
    public static String translateToUnicode(String text) {
        return encodeToUnicode(text);
    }

    /**
     * Converts text to the braille-font representation produced by the core engine.
     *
     * @param text text to convert
     * @return the core engine's braille-font representation
     * @throws NullPointerException if {@code text} is {@code null}
     * @throws BraillifyException if the core cannot convert the input
     */
    public static String encodeToBrailleFont(String text) {
        Objects.requireNonNull(text, "text must not be null");
        NativeLibraryLoader.ensureLoaded();
        return translateToBrailleFontNative(text);
    }

    /**
     * Former name of {@link #encodeToBrailleFont(String)}.
     *
     * @param text text to convert
     * @return the core engine's braille-font representation
     * @deprecated use {@link #encodeToBrailleFont(String)}
     */
    @Deprecated
    public static String translateToBrailleFont(String text) {
        return encodeToBrailleFont(text);
    }

    /**
     * Converts text read in a named context to braille cell values. The context
     * ({@code "science"}, {@code "math"}, {@code "korean"}, ...) decides input
     * whose print shape alone does not, such as {@code 44+XX} in science.
     *
     * @param text text to convert
     * @param context context name
     * @return one byte per braille cell
     * @throws NullPointerException if {@code text} or {@code context} is {@code null}
     * @throws BraillifyException if the context is unknown or the core cannot convert the input
     */
    public static byte[] encode(String text, String context) {
        Objects.requireNonNull(text, "text must not be null");
        Objects.requireNonNull(context, "context must not be null");
        NativeLibraryLoader.ensureLoaded();
        return encodeInContextNative(text, context);
    }

    /**
     * Converts text read in a named context to Unicode braille characters.
     *
     * @param text text to convert
     * @param context context name, as for {@link #encode(String, String)}
     * @return Unicode braille text
     * @throws NullPointerException if {@code text} or {@code context} is {@code null}
     * @throws BraillifyException if the context is unknown or the core cannot convert the input
     */
    public static String encodeToUnicode(String text, String context) {
        Objects.requireNonNull(text, "text must not be null");
        Objects.requireNonNull(context, "context must not be null");
        NativeLibraryLoader.ensureLoaded();
        return translateToUnicodeInContextNative(text, context);
    }

    /**
     * Former name of {@link #encodeToUnicode(String, String)}.
     *
     * @param text text to convert
     * @param context context name
     * @return Unicode braille text
     * @deprecated use {@link #encodeToUnicode(String, String)}
     */
    @Deprecated
    public static String translateToUnicode(String text, String context) {
        return encodeToUnicode(text, context);
    }

    /**
     * Converts text read in a named context to the braille-font representation.
     *
     * @param text text to convert
     * @param context context name, as for {@link #encode(String, String)}
     * @return the core engine's braille-font representation
     * @throws NullPointerException if {@code text} or {@code context} is {@code null}
     * @throws BraillifyException if the context is unknown or the core cannot convert the input
     */
    public static String encodeToBrailleFont(String text, String context) {
        Objects.requireNonNull(text, "text must not be null");
        Objects.requireNonNull(context, "context must not be null");
        NativeLibraryLoader.ensureLoaded();
        return translateToBrailleFontInContextNative(text, context);
    }

    /**
     * Former name of {@link #encodeToBrailleFont(String, String)}.
     *
     * @param text text to convert
     * @param context context name
     * @return the core engine's braille-font representation
     * @deprecated use {@link #encodeToBrailleFont(String, String)}
     */
    @Deprecated
    public static String translateToBrailleFont(String text, String context) {
        return encodeToBrailleFont(text, context);
    }

    /**
     * Registers a braille encoder for another language. Korean ({@code "ko"}) is
     * built in and cannot be replaced; registering a language again replaces its
     * plugin.
     *
     * <p>The plugin receives the text and returns Unicode braille (U+2800 through
     * U+28FF, with {@code '\n'} as a line break). It may be called from any thread
     * that asks for a conversion. An exception it throws reaches the caller as a
     * {@link BraillifyException}.
     *
     * @param language language tag such as {@code "ja"}; case is ignored
     * @param plugin function from text to Unicode braille
     * @throws NullPointerException if {@code language} or {@code plugin} is {@code null}
     * @throws BraillifyException if the tag is empty or names the built-in language
     */
    public static void registerPlugin(String language, Function<String, String> plugin) {
        Objects.requireNonNull(language, "language must not be null");
        Objects.requireNonNull(plugin, "plugin must not be null");
        NativeLibraryLoader.ensureLoaded();
        registerPluginNative(language, plugin);
    }

    /**
     * Removes the plugin registered for a language.
     *
     * @param language language tag
     * @return whether a plugin was registered for it
     * @throws NullPointerException if {@code language} is {@code null}
     */
    public static boolean unregisterPlugin(String language) {
        Objects.requireNonNull(language, "language must not be null");
        NativeLibraryLoader.ensureLoaded();
        return unregisterPluginNative(language);
    }

    /**
     * Converts text in the given language to six-dot braille cell values, with
     * 255 for a line break. {@code "ko"} is the built-in Korean engine; any other
     * language needs a registered plugin.
     *
     * @param language language tag
     * @param text text to convert
     * @return one byte per braille cell
     * @throws NullPointerException if {@code language} or {@code text} is {@code null}
     * @throws BraillifyException if no plugin is registered for the language, the
     *     plugin fails, or its braille uses dots 7 or 8
     */
    public static byte[] encodeLanguage(String language, String text) {
        Objects.requireNonNull(language, "language must not be null");
        Objects.requireNonNull(text, "text must not be null");
        NativeLibraryLoader.ensureLoaded();
        return encodeLanguageNative(language, text);
    }

    /**
     * Converts text in the given language to Unicode braille characters. Eight-dot
     * braille is kept as it is.
     *
     * @param language language tag, as for {@link #encodeLanguage(String, String)}
     * @param text text to convert
     * @return Unicode braille text
     * @throws NullPointerException if {@code language} or {@code text} is {@code null}
     * @throws BraillifyException if no plugin is registered for the language or the plugin fails
     */
    public static String encodeLanguageToUnicode(String language, String text) {
        Objects.requireNonNull(language, "language must not be null");
        Objects.requireNonNull(text, "text must not be null");
        NativeLibraryLoader.ensureLoaded();
        return encodeLanguageToUnicodeNative(language, text);
    }

    private static native void registerPluginNative(String language, Object plugin);

    private static native boolean unregisterPluginNative(String language);

    private static native byte[] encodeLanguageNative(String language, String text);

    private static native String encodeLanguageToUnicodeNative(String language, String text);

    private static native byte[] encodeNative(String text);

    private static native String translateToUnicodeNative(String text);

    private static native String translateToBrailleFontNative(String text);

    private static native byte[] encodeInContextNative(String text, String context);

    private static native String translateToUnicodeInContextNative(String text, String context);

    private static native String translateToBrailleFontInContextNative(String text, String context);

    // Only exported by debug native builds. Package-private for JUnit.
    static native void panicForTestingNative();
}
