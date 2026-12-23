package braillify

/*
#include <stdlib.h>
#include <stdint.h>
#include <stddef.h>

typedef struct BraillifyPluginOutput BraillifyPluginOutput;

extern int braillify_plugin_output_set(BraillifyPluginOutput* output, const char* braille);
extern int braillify_plugin_output_fail(BraillifyPluginOutput* output, const char* message);
extern int braillify_plugin_register(const char* language, void* encode, void* user_data);
extern int braillify_plugin_unregister(const char* language);
extern uint8_t* braillify_encode_language(const char* language, const char* text, size_t* out_len);
extern char* braillify_encode_language_to_unicode(const char* language, const char* text);
extern char* braillify_get_last_error();
extern void braillify_free_string(char* ptr);
extern void braillify_free_bytes(uint8_t* ptr, size_t len);

// Defined in Go below; the one C callback every Go plugin is registered with.
extern int braillifyGoPlugin(char* text, void* userData, BraillifyPluginOutput* output);
*/
import "C"

import (
	"fmt"
	"runtime"
	"runtime/cgo"
	"unsafe"
)

// A Plugin writes text in the braille of one language, as Unicode braille
// patterns (U+2800–U+28FF) with "\n" for a line break.
type Plugin func(text string) (string, error)

//export braillifyGoPlugin
func braillifyGoPlugin(text *C.char, userData unsafe.Pointer, output *C.BraillifyPluginOutput) (status C.int) {
	write := func(set func(*C.BraillifyPluginOutput, *C.char) C.int, value string) C.int {
		cValue := C.CString(value)
		defer C.free(unsafe.Pointer(cValue))
		return set(output, cValue)
	}
	fail := func(message string) C.int {
		write(func(o *C.BraillifyPluginOutput, v *C.char) C.int {
			return C.braillify_plugin_output_fail(o, v)
		}, message)
		return 1
	}
	// A panic must not unwind into the native caller.
	defer func() {
		if recovered := recover(); recovered != nil {
			status = fail(fmt.Sprint("plugin panicked: ", recovered))
		}
	}()

	plugin := cgo.Handle(*(*C.uintptr_t)(userData)).Value().(Plugin)
	braille, err := plugin(C.GoString(text))
	if err != nil {
		return fail(err.Error())
	}
	return write(func(o *C.BraillifyPluginOutput, v *C.char) C.int {
		return C.braillify_plugin_output_set(o, v)
	}, braille)
}

// RegisterPlugin registers plugin as the braille of language (a BCP 47 tag
// such as "ja" or "vi"), replacing a plugin already registered for it. "ko" is
// built in and is refused.
//
// The plugin stays reachable for the life of the process: a call that is
// running when it is replaced or unregistered may still use it.
func RegisterPlugin(language string, plugin Plugin) error {
	if plugin == nil {
		return fmt.Errorf("braillify: plugin must not be nil")
	}
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()

	cLanguage := C.CString(language)
	defer C.free(unsafe.Pointer(cLanguage))

	// The native side keeps one pointer; it holds the handle of the Go function.
	handle := (*C.uintptr_t)(C.malloc(C.size_t(unsafe.Sizeof(C.uintptr_t(0)))))
	*handle = C.uintptr_t(cgo.NewHandle(plugin))

	if C.braillify_plugin_register(cLanguage, unsafe.Pointer(C.braillifyGoPlugin), unsafe.Pointer(handle)) != 0 {
		cgo.Handle(*handle).Delete()
		C.free(unsafe.Pointer(handle))
		return pluginLastError()
	}
	return nil
}

// UnregisterPlugin removes the plugin of language and reports whether there
// was one.
func UnregisterPlugin(language string) (bool, error) {
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()

	cLanguage := C.CString(language)
	defer C.free(unsafe.Pointer(cLanguage))

	status := C.braillify_plugin_unregister(cLanguage)
	if status < 0 {
		return false, pluginLastError()
	}
	return status == 1, nil
}

// EncodeLanguageToUnicode converts text to the braille of language as a
// Unicode string. "ko" is the built-in Korean braille; any other language
// needs a registered plugin.
func EncodeLanguageToUnicode(language, text string) (string, error) {
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()

	cLanguage := C.CString(language)
	defer C.free(unsafe.Pointer(cLanguage))
	cText := C.CString(text)
	defer C.free(unsafe.Pointer(cText))

	result := C.braillify_encode_language_to_unicode(cLanguage, cText)
	if result == nil {
		return "", pluginLastError()
	}
	defer C.braillify_free_string(result)

	return C.GoString(result), nil
}

// EncodeLanguage converts text to the braille of language as six-dot cells.
// It fails for a text with an eight-dot cell; read that with
// EncodeLanguageToUnicode.
func EncodeLanguage(language, text string) ([]byte, error) {
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()

	cLanguage := C.CString(language)
	defer C.free(unsafe.Pointer(cLanguage))
	cText := C.CString(text)
	defer C.free(unsafe.Pointer(cText))

	var outLen C.size_t
	result := C.braillify_encode_language(cLanguage, cText, &outLen)
	if result == nil {
		return nil, pluginLastError()
	}
	defer C.braillify_free_bytes(result, outLen)

	return C.GoBytes(unsafe.Pointer(result), C.int(outLen)), nil
}

func pluginLastError() error {
	errPtr := C.braillify_get_last_error()
	if errPtr == nil {
		return fmt.Errorf("braillify: unknown error")
	}
	defer C.braillify_free_string(errPtr)
	return fmt.Errorf("%s", C.GoString(errPtr))
}
