//! 약자·약어를 쓰지 않는 한글 점자 — 규정 밖의 점역 선택.
//!
//! 2024 개정 한국 점자 규정에는 약자 없는 한글 점자가 없다. 제13·15항은 "약자를
//! 사용하여 적는다", 제18항은 "약어를 사용하여 적는다"고 정하고, 제4항은 같은
//! 글자를 두 가지로 적지 않도록 이 규정의 점자를 표준으로 삼는다. 제3항의
//! "풀어쓰기"는 자모를 차례로 적는다는 뜻이지 약자를 쓰지 않는다는 뜻이 아니다.
//!
//! 그래도 점자를 배우는 사람이나 점역을 글자 하나하나 맞춰 보는 사람에게는 약자
//! 없이 첫소리·모음·받침을 모두 적은 점자가 쓸모 있다. 그래서 호출하는 쪽이 고를
//! 때에만([`crate::EncodeOptions::korean_contractions`] 를 `false` 로) 다음을
//! 쓰지 않는다.
//!
//! - 제13항 글자 약자(가·나·다·마·바·사·자·카·타·파·하)와 그 [붙임](받침이
//!   있거나 첫소리가 된소리인 글자),
//! - 제14항(약자를 쓰지 않는 경우)과 그 [다만]·[붙임] — 약자를 쓰지 않으니 따로
//!   정할 것이 없다,
//! - 제15항 글자 약자(억·언·얼·연·열·영·옥·온·옹·운·울·은·을·인·것)와 그 [붙임],
//! - 제16항 '까, 싸, 껏'과 그 [붙임], 제17항 '성, 썽, 정, 쩡, 청',
//! - 제18항 단어 약어(그래서·그러나·그러면·그러므로·그런데·그리고·그리하여)와
//!   그 [붙임]·[다만].
//!
//! 글자는 제1–7항의 자모 점형으로 첫소리(된소리는 제2항의 된소리표와 함께)·모음·
//! 받침을 차례로 적는다. 자모의 점형을 정한 제1–12항은 그대로 따른다. 제4항의
//! 쌍받침 'ㅆ' ⠌ 은 규정이 "약자"라고 부르지만 받침 'ㅆ'의 점형은 그것 하나뿐이라
//! 그대로 적고, 제11·12항의 구분표도 모음이 이어지는 자리이므로 그대로 넣는다.
//! 숫자·문장 부호·띄어쓰기·로마자·수학도 규정대로다. 다만 제44항 [다만]은 '운'의
//! *약자* ⠛ 가 숫자 7 과 같아서 띄어 쓰게 하므로, 약자를 쓰지 않은 '운'(⠍⠒)은
//! 숫자 뒤에 붙여 쓴다.
//!
//! 엔진은 글의 일부(표의 칸, 문단)를 위해 공개 점역 함수를 다시 부르므로, 이 선택은
//! 가장 바깥 호출 하나 동안 [`Scope`] 가 쥐고 있고 그 안의 모든 점역이 따른다.

use std::cell::Cell;

thread_local! {
    static UNCONTRACTED: Cell<bool> = const { Cell::new(false) };
}

/// 한 번의 점역 호출과 그 안에서 다시 부르는 점역 동안 약자 선택을 쥔다.
///
/// 안쪽 호출이 약자를 다시 켤 수는 없다: 약자 없이 점역하는 글의 일부를 기본
/// 옵션으로 다시 점역해도 약자 없이 적는다.
pub(crate) struct Scope {
    previous: bool,
}

impl Scope {
    pub(crate) fn enter(uncontracted: bool) -> Self {
        let previous = UNCONTRACTED.with(|flag| {
            let previous = flag.get();
            flag.set(previous || uncontracted);
            previous
        });
        Self { previous }
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        UNCONTRACTED.with(|flag| flag.set(self.previous));
    }
}

/// 지금 점역하는 글이 약자·약어 없이 적도록 요청되었는가.
pub fn is_uncontracted() -> bool {
    UNCONTRACTED.with(Cell::get)
}

#[cfg(test)]
mod tests {
    //! 기대값은 제1–7항의 자모 점형(PDF 9–12쪽, 인쇄 3–6쪽)에서 글자마다 맞춰 본
    //! 것이다: 첫소리 ㄱ⠈ ㄴ⠉ ㄷ⠊ ㄹ⠐ ㅁ⠑ ㅂ⠘ ㅅ⠠ ㅈ⠨ ㅊ⠰ ㅋ⠋ ㅌ⠓ ㅍ⠙ ㅎ⠚
    //! (첫소리 ㅇ은 적지 않고, 된소리는 된소리표 ⠠ 를 앞세운다), 모음 ㅏ⠣ ㅓ⠎
    //! ㅕ⠱ ㅗ⠥ ㅜ⠍ ㅡ⠪ ㅣ⠕ ㅐ⠗ ㅔ⠝ ㅖ⠌ ㅟ⠍⠗, 받침 ㄱ⠁ ㄴ⠒ ㄹ⠂ ㅁ⠢ ㅅ⠄ ㅇ⠶
    //! ㅈ⠅ ㄲ⠁⠁ ㅆ⠌.
    use super::*;
    use crate::{EncodeOptions, encode_to_unicode_with_options};

    fn uncontracted(text: &str) -> String {
        let options = EncodeOptions {
            korean_contractions: false,
            ..Default::default()
        };
        encode_to_unicode_with_options(text, &options).expect("text encodes")
    }

    fn contracted(text: &str) -> String {
        encode_to_unicode_with_options(text, &EncodeOptions::default()).expect("text encodes")
    }

    /// 제13항(PDF 15쪽, 인쇄 9쪽)의 글자 약자 11개와 그 [붙임](받침이 있거나
    /// 첫소리가 된소리인 글자)을 첫소리+모음(+받침)으로 적는다.
    #[rstest::rstest]
    #[case::ga("가", "⠈⠣")]
    #[case::na("나", "⠉⠣")]
    #[case::da("다", "⠊⠣")]
    #[case::ma("마", "⠑⠣")]
    #[case::ba("바", "⠘⠣")]
    #[case::sa("사", "⠠⠣")]
    #[case::ja("자", "⠨⠣")]
    #[case::ka("카", "⠋⠣")]
    #[case::ta("타", "⠓⠣")]
    #[case::pa("파", "⠙⠣")]
    #[case::ha("하", "⠚⠣")]
    #[case::with_final_gangsan("강산", "⠈⠣⠶⠠⠣⠒")]
    #[case::with_final_natjam("낮잠", "⠉⠣⠅⠨⠣⠢")]
    #[case::fortis_kkamagwi("까마귀", "⠠⠈⠣⠑⠣⠈⠍⠗")]
    #[case::fortis_ttanim("따님", "⠠⠊⠣⠉⠕⠢")]
    #[case::fortis_oppa("오빠", "⠥⠠⠘⠣")]
    #[case::fortis_ssaguryeo("싸구려", "⠠⠠⠣⠈⠍⠐⠱")]
    #[case::fortis_jjajang("짜장", "⠠⠨⠣⠨⠣⠶")]
    fn rule_13_syllables_are_spelled_out(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(uncontracted(text), expected);
    }

    /// 제14항(PDF 15–16쪽, 인쇄 9–10쪽)은 모음 앞에서 약자를 쓰지 않는 규정이라
    /// '나이·하얀'은 두 선택이 같다. [붙임] '팠'은 어느 쪽이든 'ㅏ'를 적고, 뒤의
    /// '다'만 약자 ⠊ 와 풀어 쓴 ⠊⠣ 로 갈린다.
    #[rstest::rstest]
    #[case::nai("나이", "⠉⠣⠕", "⠉⠣⠕")]
    #[case::hayan("하얀", "⠚⠣⠜⠒", "⠚⠣⠜⠒")]
    #[case::patda("팠다", "⠙⠣⠌⠊⠣", "⠙⠣⠌⠊")]
    fn rule_14(#[case] text: &str, #[case] off: &str, #[case] on: &str) {
        assert_eq!(uncontracted(text), off);
        assert_eq!(contracted(text), on);
    }

    /// 제15항(PDF 16–17쪽, 인쇄 10–11쪽)의 글자 약자 15개와 그 [붙임](약자가
    /// 포함된 글자).
    #[rstest::rstest]
    #[case::eok("억", "⠎⠁")]
    #[case::eon("언", "⠎⠒")]
    #[case::eol("얼", "⠎⠂")]
    #[case::yeon("연", "⠱⠒")]
    #[case::yeol("열", "⠱⠂")]
    #[case::yeong("영", "⠱⠶")]
    #[case::ok("옥", "⠥⠁")]
    #[case::on("온", "⠥⠒")]
    #[case::ong("옹", "⠥⠶")]
    #[case::un("운", "⠍⠒")]
    #[case::ul("울", "⠍⠂")]
    #[case::eun("은", "⠪⠒")]
    #[case::eul("을", "⠪⠂")]
    #[case::in_("인", "⠕⠒")]
    #[case::geot("것", "⠈⠎⠄")]
    #[case::geosida("것이다", "⠈⠎⠄⠕⠊⠣")]
    #[case::containing_deokmang("덕망", "⠊⠎⠁⠑⠣⠶")]
    #[case::containing_kkeokda("꺾다", "⠠⠈⠎⠁⠁⠊⠣")]
    #[case::containing_neok("넋", "⠉⠎⠁⠄")]
    #[case::containing_sundubu("순두부", "⠠⠍⠒⠊⠍⠘⠍")]
    #[case::containing_gagok("가곡", "⠈⠣⠈⠥⠁")]
    #[case::containing_gyeoul("겨울", "⠈⠱⠍⠂")]
    fn rule_15_syllables_are_spelled_out(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(uncontracted(text), expected);
    }

    /// 제16항(PDF 17쪽, 인쇄 11쪽) '까, 싸, 껏'과 [붙임] '껐', 제17항(PDF 18쪽,
    /// 인쇄 12쪽) '성, 썽, 정, 쩡, 청'. 된소리는 제2항대로 된소리표 ⠠ 뒤에
    /// 첫소리를 적으므로 '싸'는 ⠠ + ㅅ⠠ + ㅏ⠣ 이다.
    #[rstest::rstest]
    #[case::kkachi("까치", "⠠⠈⠣⠰⠕")]
    #[case::ssarinamu("싸리나무", "⠠⠠⠣⠐⠕⠉⠣⠑⠍")]
    #[case::himkkeot("힘껏", "⠚⠕⠢⠠⠈⠎⠄")]
    #[case::kkeotda("껐다", "⠠⠈⠎⠌⠊⠣")]
    #[case::seongga("성가", "⠠⠎⠶⠈⠣")]
    #[case::malsseong("말썽", "⠑⠣⠂⠠⠠⠎⠶")]
    #[case::jeongseong("정성", "⠨⠎⠶⠠⠎⠶")]
    #[case::eojeongjjeong("어정쩡", "⠎⠨⠎⠶⠠⠨⠎⠶")]
    #[case::cheongnyeon("청년", "⠰⠎⠶⠉⠱⠒")]
    #[case::syeong("셩", "⠠⠱⠶")]
    fn rules_16_and_17_are_spelled_out(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(uncontracted(text), expected);
    }

    /// 제18항(PDF 18–19쪽, 인쇄 12–13쪽)의 약어 7개와 그 [붙임](약어 뒤에 글자가
    /// 붙은 말). [다만](약어 앞에 글자가 붙은 말)은 두 선택이 같다.
    #[rstest::rstest]
    #[case::geuraeseo("그래서", "⠈⠪⠐⠗⠠⠎")]
    #[case::geureona("그러나", "⠈⠪⠐⠎⠉⠣")]
    #[case::geureomyeon("그러면", "⠈⠪⠐⠎⠑⠱⠒")]
    #[case::geureomeuro("그러므로", "⠈⠪⠐⠎⠑⠪⠐⠥")]
    #[case::geureonde("그런데", "⠈⠪⠐⠎⠒⠊⠝")]
    #[case::geurigo("그리고", "⠈⠪⠐⠕⠈⠥")]
    #[case::geurihayeo("그리하여", "⠈⠪⠐⠕⠚⠣⠱")]
    #[case::followed_geuraeseoinji("그래서인지", "⠈⠪⠐⠗⠠⠎⠕⠒⠨⠕")]
    #[case::brief_example("그래서 사람", "⠈⠪⠐⠗⠠⠎⠀⠠⠣⠐⠣⠢")]
    fn rule_18_words_are_spelled_out(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(uncontracted(text), expected);
    }

    #[test]
    fn rule_18_proviso_is_the_same_either_way() {
        assert_eq!(uncontracted("오그리고"), "⠥⠈⠪⠐⠕⠈⠥");
        assert_eq!(contracted("오그리고"), "⠥⠈⠪⠐⠕⠈⠥");
    }

    /// 약자와 맞닿은 규정. 제11항(PDF 14쪽, 인쇄 8쪽)의 구분표는 모음 뒤 '예'에
    /// 그대로 넣고, 제44항 [다만](PDF 34쪽, 인쇄 28쪽)은 '운'의 *약자*만 띄우므로
    /// 풀어 적은 '운'(⠍⠒)은 숫자 뒤에 붙인다. 'ㄴ, ㄷ, ㅁ…' 첫소리는 그대로 띄운다.
    #[rstest::rstest]
    #[case::ye_after_spelled_out_ja("자예", "⠨⠣⠤⠌", "⠨⠤⠌")]
    #[case::un_after_a_number("5운6기", "⠼⠑⠍⠒⠼⠋⠈⠕", "⠼⠑⠀⠛⠼⠋⠈⠕")]
    #[case::nyeon_after_a_number("1년", "⠼⠁⠀⠉⠱⠒", "⠼⠁⠀⠉⠡")]
    fn neighbouring_rules(#[case] text: &str, #[case] off: &str, #[case] on: &str) {
        assert_eq!(uncontracted(text), off);
        assert_eq!(contracted(text), on);
    }

    /// 숫자·문장 부호·로마자는 규정대로 적는다. 영어 약자는
    /// [`crate::EncodeOptions::english_contractions`] 가 따로 정하므로 'the'는
    /// 그대로 ⠮ 이다.
    #[rstest::rstest]
    #[case::greeting("안녕하세요.", "⠣⠒⠉⠱⠶⠚⠣⠠⠝⠬⠲", "⠣⠒⠉⠻⠚⠠⠝⠬⠲")]
    #[case::roman_passage(
        "나는 the chat을 읽었다.",
        "⠉⠣⠉⠪⠒⠀⠴⠮⠀⠡⠁⠞⠲⠪⠂⠀⠕⠂⠁⠎⠌⠊⠣⠲",
        "⠉⠉⠵⠀⠴⠮⠀⠡⠁⠞⠲⠮⠀⠕⠂⠁⠎⠌⠊⠲"
    )]
    #[case::number("3개", "⠼⠉⠈⠗", "⠼⠉⠈⠗")]
    fn everything_else_follows_the_regulation(
        #[case] text: &str,
        #[case] off: &str,
        #[case] on: &str,
    ) {
        assert_eq!(uncontracted(text), off);
        assert_eq!(contracted(text), on);
    }

    #[test]
    fn the_choice_holds_for_nested_calls_and_ends_with_the_scope() {
        assert!(!is_uncontracted());
        {
            let _outer = Scope::enter(true);
            assert!(is_uncontracted());
            {
                // 안쪽의 기본 호출도 바깥의 선택을 따른다.
                let _inner = Scope::enter(false);
                assert!(is_uncontracted());
            }
            assert!(is_uncontracted());
        }
        assert!(!is_uncontracted());
    }
}
