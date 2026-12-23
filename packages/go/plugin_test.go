package braillify

import (
	"errors"
	"strings"
	"testing"
)

func fullCells(text string) (string, error) {
	return strings.Repeat("⠿", len([]rune(text))), nil
}

func TestRegisteredPluginEncodesItsLanguage(t *testing.T) {
	if err := RegisterPlugin("x-go", fullCells); err != nil {
		t.Fatalf("RegisterPlugin: %v", err)
	}
	unicode, err := EncodeLanguageToUnicode("x-go", "ab")
	if err != nil || unicode != "⠿⠿" {
		t.Fatalf("EncodeLanguageToUnicode = %q, %v", unicode, err)
	}
	cells, err := EncodeLanguage("X-Go", "ab")
	if err != nil || len(cells) != 2 || cells[0] != 63 || cells[1] != 63 {
		t.Fatalf("EncodeLanguage = %v, %v", cells, err)
	}
	if removed, err := UnregisterPlugin("x-go"); err != nil || !removed {
		t.Fatalf("UnregisterPlugin = %v, %v", removed, err)
	}
	if removed, err := UnregisterPlugin("x-go"); err != nil || removed {
		t.Fatalf("second UnregisterPlugin = %v, %v", removed, err)
	}
	if _, err := EncodeLanguageToUnicode("x-go", "ab"); err == nil {
		t.Fatal("an unregistered language must be an error")
	}
}

func TestPluginErrorAndPanicReachTheCaller(t *testing.T) {
	if err := RegisterPlugin("x-go-error", func(string) (string, error) {
		return "", errors.New("no braille today")
	}); err != nil {
		t.Fatalf("RegisterPlugin: %v", err)
	}
	if _, err := EncodeLanguageToUnicode("x-go-error", "a"); err == nil || !strings.Contains(err.Error(), "no braille today") {
		t.Fatalf("plugin error = %v", err)
	}
	UnregisterPlugin("x-go-error")

	if err := RegisterPlugin("x-go-panic", func(string) (string, error) {
		panic("boom")
	}); err != nil {
		t.Fatalf("RegisterPlugin: %v", err)
	}
	if _, err := EncodeLanguageToUnicode("x-go-panic", "a"); err == nil || !strings.Contains(err.Error(), "boom") {
		t.Fatalf("plugin panic = %v", err)
	}
	UnregisterPlugin("x-go-panic")
}

func TestKoreanIsBuiltIn(t *testing.T) {
	want, err := EncodeToUnicode("안녕하세요")
	if err != nil {
		t.Fatalf("EncodeToUnicode: %v", err)
	}
	got, err := EncodeLanguageToUnicode("ko", "안녕하세요")
	if err != nil || got != want {
		t.Fatalf("EncodeLanguageToUnicode(ko) = %q, %v; want %q", got, err, want)
	}
	if err := RegisterPlugin("ko", fullCells); err == nil {
		t.Fatal("ko must not be replaceable")
	}
	if err := RegisterPlugin("x-go-nil", nil); err == nil {
		t.Fatal("a nil plugin must be refused")
	}
}
