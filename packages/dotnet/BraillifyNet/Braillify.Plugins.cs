namespace Braillify;

using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

/// <summary>
/// 언어 플러그인: 이 라이브러리가 직접 구현하지 않는 언어의 점자.
/// </summary>
public static partial class Braillify
{
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate int PluginEncode(IntPtr text, IntPtr userData, IntPtr output);

    // 네이티브 쪽은 함수 포인터만 들고 있으므로, 등록한 대리자를 여기서 붙잡아 둔다.
    // 교체되거나 해제된 대리자도 실행 중인 호출이 있을 수 있어 지우지 않는다.
    private static readonly List<PluginEncode> RegisteredPlugins = new List<PluginEncode>();

    /// <summary>
    /// 언어 태그(예: "ja", "vi")에 플러그인을 등록합니다. 같은 언어에 이미 있으면 바꿉니다.
    /// </summary>
    /// <param name="language">BCP 47 언어 태그. "ko" 는 내장이라 등록할 수 없습니다.</param>
    /// <param name="encode">글을 유니코드 점자(U+2800–U+28FF, 줄바꿈은 \n)로 바꾸는 함수</param>
    /// <exception cref="ArgumentNullException">인자가 null인 경우</exception>
    /// <exception cref="BraillifyException">언어 태그가 아니거나 "ko" 인 경우</exception>
    public static void RegisterPlugin(string language, Func<string, string> encode)
    {
        RequireNonNull(language, nameof(language));
        if (encode == null)
        {
            throw new ArgumentNullException(nameof(encode));
        }

        PluginEncode callback = (text, _, output) =>
        {
            try
            {
                string braille = encode(PtrToStringUtf8(text));
                if (braille == null)
                {
                    WritePluginOutput(output, "the plugin returned null", NativeMethods.braillify_plugin_output_fail);
                    return 1;
                }

                return WritePluginOutput(output, braille, NativeMethods.braillify_plugin_output_set);
            }
            catch (Exception exception)
            {
                // 관리 코드의 예외가 네이티브 경계를 넘지 않게 한다.
                WritePluginOutput(output, exception.Message, NativeMethods.braillify_plugin_output_fail);
                return 1;
            }
        };

        IntPtr languagePtr = StringToUtf8Ptr(language);
        try
        {
            lock (RegisteredPlugins)
            {
                IntPtr function = Marshal.GetFunctionPointerForDelegate(callback);
                if (NativeMethods.braillify_plugin_register(languagePtr, function, IntPtr.Zero) != 0)
                {
                    ThrowLastError();
                }

                RegisteredPlugins.Add(callback);
            }
        }
        finally
        {
            Marshal.FreeHGlobal(languagePtr);
        }
    }

    /// <summary>
    /// 언어의 플러그인을 지웁니다.
    /// </summary>
    /// <returns>지운 플러그인이 있었으면 true</returns>
    public static bool UnregisterPlugin(string language)
    {
        RequireNonNull(language, nameof(language));
        IntPtr languagePtr = StringToUtf8Ptr(language);
        try
        {
            int status = NativeMethods.braillify_plugin_unregister(languagePtr);
            if (status < 0)
            {
                ThrowLastError();
            }

            return status == 1;
        }
        finally
        {
            Marshal.FreeHGlobal(languagePtr);
        }
    }

    /// <summary>
    /// 언어를 밝혀 텍스트를 점자 유니코드 문자열로 인코딩합니다. "ko" 는 내장 한국어입니다.
    /// </summary>
    /// <exception cref="BraillifyException">플러그인이 없거나 인코딩에 실패한 경우</exception>
    public static string EncodeLanguageToUnicode(string language, string text) =>
        TranslateInContext(language, text, NativeMethods.braillify_encode_language_to_unicode);

    /// <summary>
    /// 언어를 밝혀 텍스트를 6점 점자 바이트 배열로 인코딩합니다.
    /// 8점 점자가 든 결과는 담을 수 없으므로 <see cref="EncodeLanguageToUnicode"/> 를 씁니다.
    /// </summary>
    /// <exception cref="BraillifyException">플러그인이 없거나 인코딩에 실패한 경우</exception>
    public static byte[] EncodeLanguage(string language, string text)
    {
        RequireNonNull(language, nameof(language));
        RequireNonNull(text, nameof(text));
        IntPtr languagePtr = StringToUtf8Ptr(language);
        IntPtr textPtr = StringToUtf8Ptr(text);
        try
        {
            IntPtr resultPtr = NativeMethods.braillify_encode_language(languagePtr, textPtr, out UIntPtr length);
            if (resultPtr == IntPtr.Zero)
            {
                ThrowLastError();
            }

            try
            {
                var len = (int)length.ToUInt32();
                var result = new byte[len];
                Marshal.Copy(resultPtr, result, 0, len);
                return result;
            }
            finally
            {
                NativeMethods.braillify_free_bytes(resultPtr, length);
            }
        }
        finally
        {
            Marshal.FreeHGlobal(languagePtr);
            Marshal.FreeHGlobal(textPtr);
        }
    }

    private static int WritePluginOutput(IntPtr output, string value, Func<IntPtr, IntPtr, int> write)
    {
        IntPtr valuePtr = StringToUtf8Ptr(value);
        try
        {
            return write(output, valuePtr);
        }
        finally
        {
            Marshal.FreeHGlobal(valuePtr);
        }
    }
}
