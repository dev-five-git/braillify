package io.github.kdyann.braillify;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.function.Function;
import org.junit.jupiter.api.Test;

class BraillifyTest {
    @Test
    void encodeAndUnicodeRepresentTheSameCells() {
        byte[] cells = Braillify.encode("안녕하세요");
        String unicode = Braillify.encodeToUnicode("안녕하세요");

        int[] codePoints = unicode.codePoints().toArray();
        assertEquals(cells.length, codePoints.length);
        for (int index = 0; index < cells.length; index++) {
            assertEquals(0x2800 + Byte.toUnsignedInt(cells[index]), codePoints[index]);
        }
    }

    @Test
    void brailleFontResultMatchesTheCoreUnicodeRepresentation() {
        assertEquals(Braillify.encodeToUnicode("점자"),
                Braillify.encodeToBrailleFont("점자"));
    }

    @Test
    void rejectsUnsupportedCharactersAsPublicErrors() {
        assertThrows(BraillifyException.class, () -> Braillify.encode("😀"));
    }

    @Test
    void rejectsNullBeforeEnteringNativeCode() {
        assertThrows(NullPointerException.class, () -> Braillify.encode(null));
        assertThrows(NullPointerException.class, () -> Braillify.encodeToUnicode(null));
        assertThrows(NullPointerException.class, () -> Braillify.encodeToBrailleFont(null));
    }

    @Test
    void rejectsMalformedUtf16WithoutReplacement() {
        assertThrows(BraillifyException.class, () -> Braillify.encode("\uD800"));
        assertThrows(BraillifyException.class, () -> Braillify.encode("\uDC00"));
        assertThrows(BraillifyException.class, () -> Braillify.encode("\uDC00\uD800"));
    }

    @Test
    void preservesEmbeddedNulUntilTheCoreRejectsIt() {
        assertThrows(BraillifyException.class, () -> Braillify.encode("a\u0000b"));
    }

    @Test
    void nativePanicsBecomeInternalErrors() {
        NativeLibraryLoader.ensureLoaded();
        assertThrows(BraillifyInternalException.class, Braillify::panicForTestingNative);
    }

    @Test
    void callsFromSeveralThreadsDoNotLeakEncoderState() throws Exception {
        byte[] expected = Braillify.encode("안녕 hello 123");
        ExecutorService executor = Executors.newFixedThreadPool(8);
        try {
            List<Callable<byte[]>> calls = new ArrayList<>();
            for (int index = 0; index < 128; index++) {
                calls.add(() -> Braillify.encode("안녕 hello 123"));
            }
            List<Future<byte[]>> futures = executor.invokeAll(calls);
            for (Future<byte[]> future : futures) {
                assertArrayEquals(expected, future.get());
            }
        } finally {
            executor.shutdownNow();
        }
    }

    @Test
    void theNamedContextDecidesHowTextIsRead() {
        assertEquals("⠴⠏⠠⠕⠠⠓", Braillify.encodeToUnicode("pOH", "science"));
        assertEquals("⠴⠏⠠⠠⠕⠓⠲", Braillify.encodeToUnicode("pOH", "korean"));
        assertEquals("⠴⠏⠠⠕⠠⠓", Braillify.encodeToBrailleFont("pOH", "science"));
        assertEquals(6, Braillify.encode("pOH", "science").length);
    }

    @Test
    void rejectsAnUnknownOrNullContext() {
        assertThrows(BraillifyException.class, () -> Braillify.encodeToUnicode("pOH", "chemistry"));
        assertThrows(NullPointerException.class, () -> Braillify.encode("pOH", null));
    }

    @Test
    @SuppressWarnings("deprecation")
    void formerTranslateNamesReturnTheSameResults() {
        assertEquals(Braillify.encodeToUnicode("점자"), Braillify.translateToUnicode("점자"));
        assertEquals(Braillify.encodeToBrailleFont("점자"), Braillify.translateToBrailleFont("점자"));
        assertEquals(Braillify.encodeToUnicode("pOH", "science"),
                Braillify.translateToUnicode("pOH", "science"));
        assertEquals(Braillify.encodeToBrailleFont("pOH", "science"),
                Braillify.translateToBrailleFont("pOH", "science"));
    }

    @Test
    void aRegisteredPluginEncodesItsLanguage() {
        Braillify.registerPlugin("x-jvm-plain", text -> text.isEmpty() ? "" : "⠁⠃\n⠉");
        try {
            assertEquals("⠁⠃\n⠉", Braillify.encodeLanguageToUnicode("X-JVM-Plain", "abc"));
            assertArrayEquals(new byte[] {1, 3, (byte) 255, 9},
                    Braillify.encodeLanguage("x-jvm-plain", "abc"));
        } finally {
            assertTrue(Braillify.unregisterPlugin("x-jvm-plain"));
        }
        assertFalse(Braillify.unregisterPlugin("x-jvm-plain"));
        assertThrows(BraillifyException.class,
                () -> Braillify.encodeLanguageToUnicode("x-jvm-plain", "abc"));
    }

    @Test
    void thePluginReceivesTheTextItWasGiven() {
        List<String> seen = new ArrayList<>();
        Braillify.registerPlugin("x-jvm-echo", text -> {
            seen.add(text);
            return "⠁";
        });
        try {
            Braillify.encodeLanguageToUnicode("x-jvm-echo", "かな 😀 tiếng");
        } finally {
            Braillify.unregisterPlugin("x-jvm-echo");
        }
        assertEquals(List.of("かな 😀 tiếng"), seen);
    }

    @Test
    void eightDotBrailleIsKeptInUnicodeAndRefusedAsCells() {
        Braillify.registerPlugin("x-jvm-eight", text -> "⣿");
        try {
            assertEquals("⣿", Braillify.encodeLanguageToUnicode("x-jvm-eight", "a"));
            assertThrows(BraillifyException.class,
                    () -> Braillify.encodeLanguage("x-jvm-eight", "a"));
        } finally {
            Braillify.unregisterPlugin("x-jvm-eight");
        }
    }

    @Test
    void aPluginFailureReachesTheCallerAsAPublicError() {
        Braillify.registerPlugin("x-jvm-throws", text -> {
            throw new IllegalStateException("no kanji reading");
        });
        Braillify.registerPlugin("x-jvm-null", text -> null);
        Braillify.registerPlugin("x-jvm-print", text -> "abc");
        try {
            BraillifyException thrown = assertThrows(BraillifyException.class,
                    () -> Braillify.encodeLanguageToUnicode("x-jvm-throws", "a"));
            assertTrue(thrown.getMessage().contains("no kanji reading"), thrown.getMessage());
            assertThrows(BraillifyException.class,
                    () -> Braillify.encodeLanguageToUnicode("x-jvm-null", "a"));
            assertThrows(BraillifyException.class,
                    () -> Braillify.encodeLanguageToUnicode("x-jvm-print", "a"));
            // The bridge is still usable after a plugin threw.
            assertEquals(Braillify.encodeToUnicode("점자"),
                    Braillify.encodeLanguageToUnicode("ko", "점자"));
        } finally {
            Braillify.unregisterPlugin("x-jvm-throws");
            Braillify.unregisterPlugin("x-jvm-null");
            Braillify.unregisterPlugin("x-jvm-print");
        }
    }

    @Test
    @SuppressWarnings({"unchecked", "rawtypes"})
    void aPluginThatReturnsSomethingElseIsRefused() {
        Function raw = text -> 42;
        Braillify.registerPlugin("x-jvm-raw", raw);
        try {
            assertThrows(BraillifyException.class,
                    () -> Braillify.encodeLanguageToUnicode("x-jvm-raw", "a"));
        } finally {
            Braillify.unregisterPlugin("x-jvm-raw");
        }
    }

    @Test
    void theBuiltInLanguageCannotBeReplacedAndNullsAreRefused() {
        assertThrows(BraillifyException.class, () -> Braillify.registerPlugin("ko", text -> "⠁"));
        assertThrows(BraillifyException.class, () -> Braillify.registerPlugin("", text -> "⠁"));
        assertThrows(NullPointerException.class, () -> Braillify.registerPlugin(null, text -> "⠁"));
        assertThrows(NullPointerException.class, () -> Braillify.registerPlugin("x-jvm-n", null));
        assertThrows(NullPointerException.class, () -> Braillify.unregisterPlugin(null));
        assertThrows(NullPointerException.class, () -> Braillify.encodeLanguage(null, "a"));
        assertThrows(NullPointerException.class,
                () -> Braillify.encodeLanguageToUnicode("ko", null));
    }

    @Test
    void aPluginIsCalledFromOtherThreads() throws Exception {
        Braillify.registerPlugin("x-jvm-threads", text -> "⠁");
        ExecutorService pool = Executors.newFixedThreadPool(4);
        try {
            List<Future<String>> results = new ArrayList<>();
            for (int index = 0; index < 32; index++) {
                results.add(pool.submit(
                        () -> Braillify.encodeLanguageToUnicode("x-jvm-threads", "a")));
            }
            for (Future<String> result : results) {
                assertEquals("⠁", result.get());
            }
        } finally {
            pool.shutdown();
            Braillify.unregisterPlugin("x-jvm-threads");
        }
    }

    @Test
    void unicodeOutputContainsOnlyBrailleCodePoints() {
        assertTrue(Braillify.encodeToUnicode("hello 안녕 123").codePoints()
                .allMatch(value -> value >= 0x2800 && value <= 0x28ff));
    }
}
