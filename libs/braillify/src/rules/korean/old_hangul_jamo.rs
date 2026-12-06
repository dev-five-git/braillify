//! 제19~27항 — 첫가끝(conjoining Jamo, U+1100–11FF·U+A960–A97F·U+D7B0–D7FF)으로
//! 적은 옛한글 음절을 자모 단위로 점역한다.
//!
//! 옛한글 음절은 완성형이 없으므로 표준 유니코드는 첫소리·가운뎃소리·끝소리
//! 자모를 잇달아 적는다(`ᄒᆞᄫᆞᅀᅡ`). 음절마다 첫소리 → 가운뎃소리 → 끝소리
//! 순서로 다음 규정을 적용한다.
//!
//! - 제19항: ㅿ·ㆁ·ㆆ 은 옛 글자표 ⠐ 를 앞세워 첫소리 ⠨·⠙·⠚, 받침 ⠅·⠲·⠴ 로 적는다.
//! - 제20항: 연서 글자(ㅱ·ㅸ·ㅹ·ㆄ·ᄛ)는 ⠐ + 바탕 자음 + 연서표 ⠶ 로 적는다.
//! - 제21·22항: 병서 글자는 ⠐ 를 앞세워 각 자음자를 어울러 적는다
//!   (ㆀ 의 ㅇ 은 첫소리 ⠛). [다만] 현재 쓰이지 않는 겹받침은 각 받침 글자를
//!   어울러 적는다 — 받침 하나하나가 옛 글자면 그 받침만 ⠐ 를 앞세운다.
//! - 제24항: 옛 자음자가 든 글자에서는 'ㅏ'를 생략하지 않는다.
//! - 제25항: 옛 모음자 ㆍ·ㆎ·ㆇ·ㆈ·ㆉ·ㆊ·ㆋ·ㆌ.
//! - 제27항: 방점(U+302E 거성, U+302F 상성)은 유니코드에서 음절 뒤에 오지만
//!   점자에서는 음절 앞에 적으므로, 정규화 단계에서 음절 앞으로 옮긴다.
//!
//! 현대 자모만으로 이루어진 첫가끝 음절(NFD 로 분해된 현대 한글)은 완성형으로
//! 다시 합쳐 현대 한글 점역을 그대로 탄다.

use std::borrow::Cow;

use crate::char_struct::{CharType, KoreanChar};
use crate::jauem::choseong::encode_choseong;
use crate::jauem::jongseong::encode_jongseong;
use crate::korean_char::encode_korean_char;
use crate::moeum::jungsong::encode_jungsong;
use crate::rules::RuleMeta;
use crate::rules::context::RuleContext;
use crate::rules::traits::{BrailleRule, Phase, RuleResult};
use crate::split::split_korean_jauem;
use crate::unicode::decode_unicode;

pub static META: RuleMeta = RuleMeta {
    section: "19",
    subsection: None,
    name: "old_hangul_conjoining_jamo",
    standard_ref: "2024 Korean Braille Standard, Ch.3 Art.19-27",
    description: "Old Hangul syllables written with conjoining Jamo, encoded jamo by jamo",
};

/// 옛 글자표 (제19항).
const OLD_LETTER: u8 = decode_unicode('⠐');
/// 연서표 (제20항).
const YEONSEO: u8 = decode_unicode('⠶');
/// 'ㅏ' (제24항에서 생략하지 않을 때).
const VOWEL_A: u8 = decode_unicode('⠣');
/// 병서 안의 첫소리 ㅇ (제21항 ㆀ "gg).
const IEUNG_INITIAL: u8 = decode_unicode('⠛');

const CHOSEONG_FILLER: char = '\u{115F}';
const JUNGSEONG_FILLER: char = '\u{1160}';

const MODERN_CHOSEONG: [char; 19] = [
    'ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ',
    'ㅌ', 'ㅍ', 'ㅎ',
];
const MODERN_JONGSEONG: [char; 27] = [
    'ㄱ', 'ㄲ', 'ㄳ', 'ㄴ', 'ㄵ', 'ㄶ', 'ㄷ', 'ㄹ', 'ㄺ', 'ㄻ', 'ㄼ', 'ㄽ', 'ㄾ', 'ㄿ', 'ㅀ', 'ㅁ',
    'ㅂ', 'ㅄ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ',
];

/// 옛 모음자 (제25항). 표에 없는 옛 모음자는 규정에 점형이 없다.
const ARCHAIC_JUNGSEONG: &[(char, &str)] = &[
    ('\u{119E}', "⠐⠼"),   // ㆍ 아래아
    ('\u{11A1}', "⠐⠼⠗"),  // ㆎ 아래애
    ('\u{1184}', "⠸⠬⠜"),  // ㆇ 요야
    ('\u{1185}', "⠸⠬⠜⠗"), // ㆈ 요얘
    ('\u{1188}', "⠸⠬⠕"),  // ㆉ 요이
    ('\u{1191}', "⠸⠩⠱"),  // ㆊ 유여
    ('\u{1192}', "⠸⠩⠌"),  // ㆋ 유예
    ('\u{1194}', "⠸⠩⠕"),  // ㆌ 유이
];

/// 연서 글자(제20항)와 그 바탕 자음. ㅹ 은 "^^7 처럼 ㅂ 을 겹쳐 적는다.
const YEONSEO_BASE: &[(char, &str)] = &[
    ('ㅱ', "ㅁ"),
    ('ㅸ', "ㅂ"),
    ('ㅹ', "ㅂㅂ"),
    ('ㆄ', "ㅍ"),
    ('\u{111B}', "ㄹ"),
];

/// 옛 첫소리 자모 → 이루는 자음자 (유니코드 자모 이름에서 기계적으로 뽑은 분해).
/// ㅿ·ㆁ·ㆆ 은 제19항, ㅱ·ㅸ·ㅹ·ㆄ·ᄛ 은 제20항 연서 글자다. 치두음·정치음은
/// 규정에 점형이 없어 넣지 않았다.
const ARCHAIC_CHOSEONG: &[(char, &str)] = &[
    ('\u{1113}', "ㄴㄱ"),     // NIEUN-KIYEOK
    ('\u{1114}', "ㄴㄴ"),     // SSANGNIEUN
    ('\u{1115}', "ㄴㄷ"),     // NIEUN-TIKEUT
    ('\u{1116}', "ㄴㅂ"),     // NIEUN-PIEUP
    ('\u{1117}', "ㄷㄱ"),     // TIKEUT-KIYEOK
    ('\u{1118}', "ㄹㄴ"),     // RIEUL-NIEUN
    ('\u{1119}', "ㄹㄹ"),     // SSANGRIEUL
    ('\u{111A}', "ㄹㅎ"),     // RIEUL-HIEUH
    ('\u{111B}', "\u{111B}"), // KAPYEOUNRIEUL
    ('\u{111C}', "ㅁㅂ"),     // MIEUM-PIEUP
    ('\u{111D}', "ㅱ"),       // KAPYEOUNMIEUM
    ('\u{111E}', "ㅂㄱ"),     // PIEUP-KIYEOK
    ('\u{111F}', "ㅂㄴ"),     // PIEUP-NIEUN
    ('\u{1120}', "ㅂㄷ"),     // PIEUP-TIKEUT
    ('\u{1121}', "ㅂㅅ"),     // PIEUP-SIOS
    ('\u{1122}', "ㅂㅅㄱ"),   // PIEUP-SIOS-KIYEOK
    ('\u{1123}', "ㅂㅅㄷ"),   // PIEUP-SIOS-TIKEUT
    ('\u{1124}', "ㅂㅅㅂ"),   // PIEUP-SIOS-PIEUP
    ('\u{1125}', "ㅂㅆ"),     // PIEUP-SSANGSIOS
    ('\u{1126}', "ㅂㅅㅈ"),   // PIEUP-SIOS-CIEUC
    ('\u{1127}', "ㅂㅈ"),     // PIEUP-CIEUC
    ('\u{1128}', "ㅂㅊ"),     // PIEUP-CHIEUCH
    ('\u{1129}', "ㅂㅌ"),     // PIEUP-THIEUTH
    ('\u{112A}', "ㅂㅍ"),     // PIEUP-PHIEUPH
    ('\u{112B}', "ㅸ"),       // KAPYEOUNPIEUP
    ('\u{112C}', "ㅹ"),       // KAPYEOUNSSANGPIEUP
    ('\u{112D}', "ㅅㄱ"),     // SIOS-KIYEOK
    ('\u{112E}', "ㅅㄴ"),     // SIOS-NIEUN
    ('\u{112F}', "ㅅㄷ"),     // SIOS-TIKEUT
    ('\u{1130}', "ㅅㄹ"),     // SIOS-RIEUL
    ('\u{1131}', "ㅅㅁ"),     // SIOS-MIEUM
    ('\u{1132}', "ㅅㅂ"),     // SIOS-PIEUP
    ('\u{1133}', "ㅅㅂㄱ"),   // SIOS-PIEUP-KIYEOK
    ('\u{1134}', "ㅅㅆ"),     // SIOS-SSANGSIOS
    ('\u{1135}', "ㅅㅇ"),     // SIOS-IEUNG
    ('\u{1136}', "ㅅㅈ"),     // SIOS-CIEUC
    ('\u{1137}', "ㅅㅊ"),     // SIOS-CHIEUCH
    ('\u{1138}', "ㅅㅋ"),     // SIOS-KHIEUKH
    ('\u{1139}', "ㅅㅌ"),     // SIOS-THIEUTH
    ('\u{113A}', "ㅅㅍ"),     // SIOS-PHIEUPH
    ('\u{113B}', "ㅅㅎ"),     // SIOS-HIEUH
    ('\u{1140}', "ㅿ"),       // PANSIOS
    ('\u{1141}', "ㅇㄱ"),     // IEUNG-KIYEOK
    ('\u{1142}', "ㅇㄷ"),     // IEUNG-TIKEUT
    ('\u{1143}', "ㅇㅁ"),     // IEUNG-MIEUM
    ('\u{1144}', "ㅇㅂ"),     // IEUNG-PIEUP
    ('\u{1145}', "ㅇㅅ"),     // IEUNG-SIOS
    ('\u{1146}', "ㅇㅿ"),     // IEUNG-PANSIOS
    ('\u{1147}', "ㅇㅇ"),     // SSANGIEUNG
    ('\u{1148}', "ㅇㅈ"),     // IEUNG-CIEUC
    ('\u{1149}', "ㅇㅊ"),     // IEUNG-CHIEUCH
    ('\u{114A}', "ㅇㅌ"),     // IEUNG-THIEUTH
    ('\u{114B}', "ㅇㅍ"),     // IEUNG-PHIEUPH
    ('\u{114C}', "ㆁ"),       // YESIEUNG
    ('\u{114D}', "ㅈㅇ"),     // CIEUC-IEUNG
    ('\u{1152}', "ㅊㅋ"),     // CHIEUCH-KHIEUKH
    ('\u{1153}', "ㅊㅎ"),     // CHIEUCH-HIEUH
    ('\u{1156}', "ㅍㅂ"),     // PHIEUPH-PIEUP
    ('\u{1157}', "ㆄ"),       // KAPYEOUNPHIEUPH
    ('\u{1158}', "ㅎㅎ"),     // SSANGHIEUH
    ('\u{1159}', "ㆆ"),       // YEORINHIEUH
    ('\u{115A}', "ㄱㄷ"),     // KIYEOK-TIKEUT
    ('\u{115B}', "ㄴㅅ"),     // NIEUN-SIOS
    ('\u{115C}', "ㄴㅈ"),     // NIEUN-CIEUC
    ('\u{115D}', "ㄴㅎ"),     // NIEUN-HIEUH
    ('\u{115E}', "ㄷㄹ"),     // TIKEUT-RIEUL
    ('\u{A960}', "ㄷㅁ"),     // TIKEUT-MIEUM
    ('\u{A961}', "ㄷㅂ"),     // TIKEUT-PIEUP
    ('\u{A962}', "ㄷㅅ"),     // TIKEUT-SIOS
    ('\u{A963}', "ㄷㅈ"),     // TIKEUT-CIEUC
    ('\u{A964}', "ㄹㄱ"),     // RIEUL-KIYEOK
    ('\u{A965}', "ㄹㄲ"),     // RIEUL-SSANGKIYEOK
    ('\u{A966}', "ㄹㄷ"),     // RIEUL-TIKEUT
    ('\u{A967}', "ㄹㄸ"),     // RIEUL-SSANGTIKEUT
    ('\u{A968}', "ㄹㅁ"),     // RIEUL-MIEUM
    ('\u{A969}', "ㄹㅂ"),     // RIEUL-PIEUP
    ('\u{A96A}', "ㄹㅃ"),     // RIEUL-SSANGPIEUP
    ('\u{A96B}', "ㄹㅸ"),     // RIEUL-KAPYEOUNPIEUP
    ('\u{A96C}', "ㄹㅅ"),     // RIEUL-SIOS
    ('\u{A96D}', "ㄹㅈ"),     // RIEUL-CIEUC
    ('\u{A96E}', "ㄹㅋ"),     // RIEUL-KHIEUKH
    ('\u{A96F}', "ㅁㄱ"),     // MIEUM-KIYEOK
    ('\u{A970}', "ㅁㄷ"),     // MIEUM-TIKEUT
    ('\u{A971}', "ㅁㅅ"),     // MIEUM-SIOS
    ('\u{A972}', "ㅂㅅㅌ"),   // PIEUP-SIOS-THIEUTH
    ('\u{A973}', "ㅂㅋ"),     // PIEUP-KHIEUKH
    ('\u{A974}', "ㅂㅎ"),     // PIEUP-HIEUH
    ('\u{A975}', "ㅆㅂ"),     // SSANGSIOS-PIEUP
    ('\u{A976}', "ㅇㄹ"),     // IEUNG-RIEUL
    ('\u{A977}', "ㅇㅎ"),     // IEUNG-HIEUH
    ('\u{A978}', "ㅉㅎ"),     // SSANGCIEUC-HIEUH
    ('\u{A979}', "ㅌㅌ"),     // SSANGTHIEUTH
    ('\u{A97A}', "ㅍㅎ"),     // PHIEUPH-HIEUH
    ('\u{A97B}', "ㅎㅅ"),     // HIEUH-SIOS
    ('\u{A97C}', "ㆆㆆ"),     // SSANGYEORINHIEUH
];

/// 옛 끝소리 자모 → 이루는 받침 글자 (제19·20항, 제22항 [다만]).
const ARCHAIC_JONGSEONG: &[(char, &str)] = &[
    ('\u{11C3}', "ㄱㄹ"),     // KIYEOK-RIEUL
    ('\u{11C4}', "ㄱㅅㄱ"),   // KIYEOK-SIOS-KIYEOK
    ('\u{11C5}', "ㄴㄱ"),     // NIEUN-KIYEOK
    ('\u{11C6}', "ㄴㄷ"),     // NIEUN-TIKEUT
    ('\u{11C7}', "ㄴㅅ"),     // NIEUN-SIOS
    ('\u{11C8}', "ㄴㅿ"),     // NIEUN-PANSIOS
    ('\u{11C9}', "ㄴㅌ"),     // NIEUN-THIEUTH
    ('\u{11CA}', "ㄷㄱ"),     // TIKEUT-KIYEOK
    ('\u{11CB}', "ㄷㄹ"),     // TIKEUT-RIEUL
    ('\u{11CC}', "ㄹㄱㅅ"),   // RIEUL-KIYEOK-SIOS
    ('\u{11CD}', "ㄹㄴ"),     // RIEUL-NIEUN
    ('\u{11CE}', "ㄹㄷ"),     // RIEUL-TIKEUT
    ('\u{11CF}', "ㄹㄷㅎ"),   // RIEUL-TIKEUT-HIEUH
    ('\u{11D0}', "ㄹㄹ"),     // SSANGRIEUL
    ('\u{11D1}', "ㄹㅁㄱ"),   // RIEUL-MIEUM-KIYEOK
    ('\u{11D2}', "ㄹㅁㅅ"),   // RIEUL-MIEUM-SIOS
    ('\u{11D3}', "ㄹㅂㅅ"),   // RIEUL-PIEUP-SIOS
    ('\u{11D4}', "ㄹㅂㅎ"),   // RIEUL-PIEUP-HIEUH
    ('\u{11D5}', "ㄹㅸ"),     // RIEUL-KAPYEOUNPIEUP
    ('\u{11D6}', "ㄹㅆ"),     // RIEUL-SSANGSIOS
    ('\u{11D7}', "ㄹㅿ"),     // RIEUL-PANSIOS
    ('\u{11D8}', "ㄹㅋ"),     // RIEUL-KHIEUKH
    ('\u{11D9}', "ㄹㆆ"),     // RIEUL-YEORINHIEUH
    ('\u{11DA}', "ㅁㄱ"),     // MIEUM-KIYEOK
    ('\u{11DB}', "ㅁㄹ"),     // MIEUM-RIEUL
    ('\u{11DC}', "ㅁㅂ"),     // MIEUM-PIEUP
    ('\u{11DD}', "ㅁㅅ"),     // MIEUM-SIOS
    ('\u{11DE}', "ㅁㅆ"),     // MIEUM-SSANGSIOS
    ('\u{11DF}', "ㅁㅿ"),     // MIEUM-PANSIOS
    ('\u{11E0}', "ㅁㅊ"),     // MIEUM-CHIEUCH
    ('\u{11E1}', "ㅁㅎ"),     // MIEUM-HIEUH
    ('\u{11E2}', "ㅱ"),       // KAPYEOUNMIEUM
    ('\u{11E3}', "ㅂㄹ"),     // PIEUP-RIEUL
    ('\u{11E4}', "ㅂㅍ"),     // PIEUP-PHIEUPH
    ('\u{11E5}', "ㅂㅎ"),     // PIEUP-HIEUH
    ('\u{11E6}', "ㅸ"),       // KAPYEOUNPIEUP
    ('\u{11E7}', "ㅅㄱ"),     // SIOS-KIYEOK
    ('\u{11E8}', "ㅅㄷ"),     // SIOS-TIKEUT
    ('\u{11E9}', "ㅅㄹ"),     // SIOS-RIEUL
    ('\u{11EA}', "ㅅㅂ"),     // SIOS-PIEUP
    ('\u{11EB}', "ㅿ"),       // PANSIOS
    ('\u{11EC}', "ㅇㄱ"),     // IEUNG-KIYEOK
    ('\u{11ED}', "ㅇㄲ"),     // IEUNG-SSANGKIYEOK
    ('\u{11EE}', "ㅇㅇ"),     // SSANGIEUNG
    ('\u{11EF}', "ㅇㅋ"),     // IEUNG-KHIEUKH
    ('\u{11F0}', "ㆁ"),       // YESIEUNG
    ('\u{11F1}', "ㆁㅅ"),     // YESIEUNG-SIOS
    ('\u{11F2}', "ㆁㅿ"),     // YESIEUNG-PANSIOS
    ('\u{11F3}', "ㅍㅂ"),     // PHIEUPH-PIEUP
    ('\u{11F4}', "ㆄ"),       // KAPYEOUNPHIEUPH
    ('\u{11F5}', "ㅎㄴ"),     // HIEUH-NIEUN
    ('\u{11F6}', "ㅎㄹ"),     // HIEUH-RIEUL
    ('\u{11F7}', "ㅎㅁ"),     // HIEUH-MIEUM
    ('\u{11F8}', "ㅎㅂ"),     // HIEUH-PIEUP
    ('\u{11F9}', "ㆆ"),       // YEORINHIEUH
    ('\u{11FA}', "ㄱㄴ"),     // KIYEOK-NIEUN
    ('\u{11FB}', "ㄱㅂ"),     // KIYEOK-PIEUP
    ('\u{11FC}', "ㄱㅊ"),     // KIYEOK-CHIEUCH
    ('\u{11FD}', "ㄱㅋ"),     // KIYEOK-KHIEUKH
    ('\u{11FE}', "ㄱㅎ"),     // KIYEOK-HIEUH
    ('\u{11FF}', "ㄴㄴ"),     // SSANGNIEUN
    ('\u{D7CB}', "ㄴㄹ"),     // NIEUN-RIEUL
    ('\u{D7CC}', "ㄴㅊ"),     // NIEUN-CHIEUCH
    ('\u{D7CD}', "ㄸ"),       // SSANGTIKEUT
    ('\u{D7CE}', "ㄸㅂ"),     // SSANGTIKEUT-PIEUP
    ('\u{D7CF}', "ㄷㅂ"),     // TIKEUT-PIEUP
    ('\u{D7D0}', "ㄷㅅ"),     // TIKEUT-SIOS
    ('\u{D7D1}', "ㄷㅅㄱ"),   // TIKEUT-SIOS-KIYEOK
    ('\u{D7D2}', "ㄷㅈ"),     // TIKEUT-CIEUC
    ('\u{D7D3}', "ㄷㅊ"),     // TIKEUT-CHIEUCH
    ('\u{D7D4}', "ㄷㅌ"),     // TIKEUT-THIEUTH
    ('\u{D7D5}', "ㄹㄲ"),     // RIEUL-SSANGKIYEOK
    ('\u{D7D6}', "ㄹㄱㅎ"),   // RIEUL-KIYEOK-HIEUH
    ('\u{D7D7}', "ㄹㄹㅋ"),   // SSANGRIEUL-KHIEUKH
    ('\u{D7D8}', "ㄹㅁㅎ"),   // RIEUL-MIEUM-HIEUH
    ('\u{D7D9}', "ㄹㅂㄷ"),   // RIEUL-PIEUP-TIKEUT
    ('\u{D7DA}', "ㄹㅂㅍ"),   // RIEUL-PIEUP-PHIEUPH
    ('\u{D7DB}', "ㄹㆁ"),     // RIEUL-YESIEUNG
    ('\u{D7DC}', "ㄹㆆㅎ"),   // RIEUL-YEORINHIEUH-HIEUH
    ('\u{D7DD}', "\u{111B}"), // KAPYEOUNRIEUL
    ('\u{D7DE}', "ㅁㄴ"),     // MIEUM-NIEUN
    ('\u{D7DF}', "ㅁㄴㄴ"),   // MIEUM-SSANGNIEUN
    ('\u{D7E0}', "ㅁㅁ"),     // SSANGMIEUM
    ('\u{D7E1}', "ㅁㅂㅅ"),   // MIEUM-PIEUP-SIOS
    ('\u{D7E2}', "ㅁㅈ"),     // MIEUM-CIEUC
    ('\u{D7E3}', "ㅂㄷ"),     // PIEUP-TIKEUT
    ('\u{D7E4}', "ㅂㄹㅍ"),   // PIEUP-RIEUL-PHIEUPH
    ('\u{D7E5}', "ㅂㅁ"),     // PIEUP-MIEUM
    ('\u{D7E6}', "ㅃ"),       // SSANGPIEUP
    ('\u{D7E7}', "ㅂㅅㄷ"),   // PIEUP-SIOS-TIKEUT
    ('\u{D7E8}', "ㅂㅈ"),     // PIEUP-CIEUC
    ('\u{D7E9}', "ㅂㅊ"),     // PIEUP-CHIEUCH
    ('\u{D7EA}', "ㅅㅁ"),     // SIOS-MIEUM
    ('\u{D7EB}', "ㅅㅸ"),     // SIOS-KAPYEOUNPIEUP
    ('\u{D7EC}', "ㅆㄱ"),     // SSANGSIOS-KIYEOK
    ('\u{D7ED}', "ㅆㄷ"),     // SSANGSIOS-TIKEUT
    ('\u{D7EE}', "ㅅㅿ"),     // SIOS-PANSIOS
    ('\u{D7EF}', "ㅅㅈ"),     // SIOS-CIEUC
    ('\u{D7F0}', "ㅅㅊ"),     // SIOS-CHIEUCH
    ('\u{D7F1}', "ㅅㅌ"),     // SIOS-THIEUTH
    ('\u{D7F2}', "ㅅㅎ"),     // SIOS-HIEUH
    ('\u{D7F3}', "ㅿㅂ"),     // PANSIOS-PIEUP
    ('\u{D7F4}', "ㅿㅸ"),     // PANSIOS-KAPYEOUNPIEUP
    ('\u{D7F5}', "ㆁㅁ"),     // YESIEUNG-MIEUM
    ('\u{D7F6}', "ㆁㅎ"),     // YESIEUNG-HIEUH
    ('\u{D7F7}', "ㅈㅂ"),     // CIEUC-PIEUP
    ('\u{D7F8}', "ㅈㅃ"),     // CIEUC-SSANGPIEUP
    ('\u{D7F9}', "ㅉ"),       // SSANGCIEUC
    ('\u{D7FA}', "ㅍㅅ"),     // PHIEUPH-SIOS
    ('\u{D7FB}', "ㅍㅌ"),     // PHIEUPH-THIEUTH
];

fn is_choseong(c: char) -> bool {
    matches!(c, '\u{1100}'..='\u{115F}' | '\u{A960}'..='\u{A97F}')
}

fn is_jungseong(c: char) -> bool {
    matches!(c, '\u{1160}'..='\u{11A7}' | '\u{D7B0}'..='\u{D7CA}')
}

fn is_jongseong(c: char) -> bool {
    matches!(c, '\u{11A8}'..='\u{11FF}' | '\u{D7CB}'..='\u{D7FF}')
}

/// 첫가끝 자모 (Hangul Jamo, Extended-A, Extended-B).
pub fn is_conjoining_jamo(c: char) -> bool {
    is_choseong(c) || is_jungseong(c) || is_jongseong(c)
}

/// 제27항 방점 — U+302E 거성(·), U+302F 상성(：).
fn is_tone_mark(c: char) -> bool {
    matches!(c, '\u{302E}' | '\u{302F}')
}

fn is_precomposed(c: char) -> bool {
    matches!(c, '\u{AC00}'..='\u{D7A3}')
}

fn modern_choseong(c: char) -> Option<char> {
    let index = (c as u32).checked_sub(0x1100)?;
    MODERN_CHOSEONG.get(index as usize).copied()
}

fn modern_jungseong(c: char) -> Option<char> {
    let index = (c as u32).checked_sub(0x1161)?;
    (index < 21)
        .then(|| char::from_u32(0x314F + index))
        .flatten()
}

fn modern_jongseong(c: char) -> Option<char> {
    let index = (c as u32).checked_sub(0x11A8)?;
    MODERN_JONGSEONG.get(index as usize).copied()
}

fn lookup(table: &'static [(char, &'static str)], c: char) -> Option<&'static str> {
    table
        .iter()
        .find(|(candidate, _)| *candidate == c)
        .map(|(_, value)| *value)
}

fn cells(unicode: &str) -> impl Iterator<Item = u8> + '_ {
    unicode.chars().map(decode_unicode)
}

fn unsupported(c: char) -> String {
    format!("Unsupported old Hangul jamo U+{:04X}", c as u32)
}

/// 완성형 음절을 첫가끝 자모로 푼다.
fn decompose(c: char, out: &mut Vec<char>) {
    let index = c as u32 - 0xAC00;
    let (l, v, t) = (index / 588, (index % 588) / 28, index % 28);
    out.extend(char::from_u32(0x1100 + l));
    out.extend(char::from_u32(0x1161 + v));
    if t > 0 {
        out.extend(char::from_u32(0x11A7 + t));
    }
}

/// 현대 자모만으로 된 `첫+가(+끝)` 한 벌이면 완성형으로 합친다.
fn compose(block: &[char]) -> Option<char> {
    let (l, v, t) = match *block {
        [l, v] => (l, v, None),
        [l, v, t] => (l, v, Some(t)),
        _ => return None,
    };
    let l = (l as u32).checked_sub(0x1100).filter(|i| *i < 19)?;
    let v = (v as u32).checked_sub(0x1161).filter(|i| *i < 21)?;
    let t = match t {
        Some(t) => (t as u32)
            .checked_sub(0x11A7)
            .filter(|i| (1..28).contains(i))?,
        None => 0,
    };
    char::from_u32(0xAC00 + (l * 21 + v) * 28 + t)
}

/// 첫가끝 음절을 점역 단위로 정리한다.
///
/// 1. 완성형 음절 뒤에 첫가끝 가운뎃소리·끝소리가 붙으면(`다ᇰ`) 한 음절이므로
///    완성형을 자모로 푼다.
/// 2. 같은 현대 자음자 첫소리 둘(`ᄀᄀ`)은 그 된소리 첫소리(`ᄁ`) 하나로 합친다
///    (현대 한글에서 된소리는 글자 하나다).
/// 3. 현대 자모만으로 된 음절(NFD 현대 한글)은 완성형으로 합친다.
/// 4. 방점(U+302E/U+302F)은 음절 뒤에서 음절 앞으로 옮긴다 (제27항: 방점은
///    글자 앞에 적는다).
pub fn normalize(text: Cow<'_, str>) -> Cow<'_, str> {
    if !text
        .chars()
        .any(|c| is_conjoining_jamo(c) || is_tone_mark(c))
    {
        return text;
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut block = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let starts_syllable = is_conjoining_jamo(c) || is_precomposed(c);
        if !starts_syllable {
            out.push(c);
            i += 1;
            continue;
        }
        block.clear();
        if is_precomposed(c) {
            i += 1;
            if chars
                .get(i)
                .is_some_and(|n| is_jungseong(*n) || is_jongseong(*n))
            {
                decompose(c, &mut block);
            } else {
                block.push(c);
            }
        } else {
            while i < chars.len() && is_choseong(chars[i]) {
                match block.last_mut() {
                    // `ᄀ`(U+1100) 바로 다음 코드 포인트가 그 된소리 `ᄁ`(U+1101)이다.
                    Some(last) if *last == chars[i] && is_doublable_choseong(chars[i]) => {
                        *last = char::from_u32(u32::from(chars[i]) + 1).unwrap_or(chars[i]);
                    }
                    _ => block.push(chars[i]),
                }
                i += 1;
            }
        }
        while i < chars.len() && is_jungseong(chars[i]) {
            block.push(chars[i]);
            i += 1;
        }
        while i < chars.len() && is_jongseong(chars[i]) {
            block.push(chars[i]);
            i += 1;
        }
        // 단독 자모(`ᄡ`, `ᄛ`)는 블록이 그 하나뿐이라 아래에서 그대로 남는다.
        while i < chars.len() && is_tone_mark(chars[i]) {
            out.push(chars[i]);
            i += 1;
        }
        match compose(&block) {
            Some(syllable) => out.push(syllable),
            None => out.extend(block.iter()),
        }
    }
    Cow::Owned(out)
}

/// 첫소리 자리에서 자음자 하나가 차지하는 셀 (옛 글자표 ⠐ 제외).
fn initial_body(letter: char, out: &mut Vec<u8>) -> Result<(), String> {
    match letter {
        'ㅇ' => out.push(IEUNG_INITIAL),
        'ㅿ' => out.push(decode_unicode('⠨')),
        'ㆁ' => out.push(decode_unicode('⠙')),
        'ㆆ' => out.push(decode_unicode('⠚')),
        _ => {
            if let Some(base) = lookup(YEONSEO_BASE, letter) {
                for c in base.chars() {
                    initial_body(c, out)?;
                }
                out.push(YEONSEO);
                return Ok(());
            }
            let (single, double) = split_korean_jauem(letter)?;
            if double.is_some() {
                out.push(decode_unicode('⠠'));
            }
            out.push(encode_choseong(single)?);
        }
    }
    Ok(())
}

/// 받침 자리에서 자음자 하나가 차지하는 셀. 옛 글자면 ⠐ 를 앞세운다.
fn final_letter(letter: char, out: &mut Vec<u8>) -> Result<(), String> {
    let old_body = match letter {
        'ㅿ' => Some('⠅'),
        'ㆁ' => Some('⠲'),
        'ㆆ' => Some('⠴'),
        _ => None,
    };
    if let Some(body) = old_body {
        out.extend([OLD_LETTER, decode_unicode(body)]);
        return Ok(());
    }
    if let Some(base) = lookup(YEONSEO_BASE, letter) {
        out.push(OLD_LETTER);
        for c in base.chars() {
            out.extend_from_slice(encode_jongseong(c)?);
        }
        out.push(YEONSEO);
        return Ok(());
    }
    out.extend_from_slice(encode_jongseong(letter)?);
    Ok(())
}

/// 된소리 글자가 있는 현대 첫소리 `ᄀ`·`ᄃ`·`ᄇ`·`ᄉ`·`ᄌ`.
fn is_doublable_choseong(c: char) -> bool {
    matches!(
        c,
        '\u{1100}' | '\u{1103}' | '\u{1107}' | '\u{1109}' | '\u{110C}'
    )
}

/// 한 음절의 첫소리 자모들. 자모 여럿으로 친 첫소리(`ᄇᄉ`)는 합용병서이므로
/// 옛 글자표 ⠐ 하나 뒤에 자음자를 차례로 적는다 (제22항: `ᄡ`→⠐⠘⠠). 그래서
/// 한 코드 포인트로 친 `ᄡ` 와 같은 점자가 된다.
fn encode_initials(initials: &[char], out: &mut Vec<u8>) -> Result<(), String> {
    if let [c] = initials {
        return encode_choseong_jamo(*c, out);
    }
    out.push(OLD_LETTER);
    for c in initials {
        if let Some(modern) = modern_choseong(*c) {
            initial_body(modern, out)?;
            continue;
        }
        let letters = lookup(ARCHAIC_CHOSEONG, *c).ok_or_else(|| unsupported(*c))?;
        for letter in letters.chars() {
            initial_body(letter, out)?;
        }
    }
    Ok(())
}

fn encode_choseong_jamo(c: char, out: &mut Vec<u8>) -> Result<(), String> {
    if c == CHOSEONG_FILLER {
        return Ok(());
    }
    if let Some(modern) = modern_choseong(c) {
        if modern == 'ㅇ' {
            return Ok(());
        }
        return initial_body(modern, out);
    }
    let letters = lookup(ARCHAIC_CHOSEONG, c).ok_or_else(|| unsupported(c))?;
    out.push(OLD_LETTER);
    for letter in letters.chars() {
        initial_body(letter, out)?;
    }
    Ok(())
}

fn encode_jungseong_jamo(c: char, out: &mut Vec<u8>) -> Result<(), String> {
    if c == JUNGSEONG_FILLER {
        return Ok(());
    }
    if let Some(modern) = modern_jungseong(c) {
        out.extend_from_slice(encode_jungsong(modern)?);
        return Ok(());
    }
    let unicode = lookup(ARCHAIC_JUNGSEONG, c).ok_or_else(|| unsupported(c))?;
    out.extend(cells(unicode));
    Ok(())
}

fn encode_jongseong_jamo(c: char, out: &mut Vec<u8>) -> Result<(), String> {
    if let Some(modern) = modern_jongseong(c) {
        out.extend_from_slice(encode_jongseong(modern)?);
        return Ok(());
    }
    let letters = lookup(ARCHAIC_JONGSEONG, c).ok_or_else(|| unsupported(c))?;
    for letter in letters.chars() {
        final_letter(letter, out)?;
    }
    Ok(())
}

/// 한 음절의 첫소리·가운뎃소리·끝소리 자모를 나눈다.
struct Syllable<'a> {
    initials: &'a [char],
    vowels: &'a [char],
    finals: &'a [char],
}

impl<'a> Syllable<'a> {
    /// `chars` 앞머리에서 음절 하나를 읽는다. 첫소리와 (채움 문자가 아닌)
    /// 가운뎃소리가 모두 있어야 음절이다.
    fn parse(chars: &'a [char]) -> Option<Self> {
        let l = chars.iter().take_while(|c| is_choseong(**c)).count();
        let v = chars[l..].iter().take_while(|c| is_jungseong(**c)).count();
        let t = chars[l + v..]
            .iter()
            .take_while(|c| is_jongseong(**c))
            .count();
        let vowels = &chars[l..l + v];
        if l == 0 || !vowels.iter().any(|c| *c != JUNGSEONG_FILLER) {
            return None;
        }
        Some(Self {
            initials: &chars[..l],
            vowels,
            finals: &chars[l + v..l + v + t],
        })
    }

    fn len(&self) -> usize {
        self.initials.len() + self.vowels.len() + self.finals.len()
    }

    fn single_modern_initial(&self) -> Option<char> {
        match self.initials {
            [c] => modern_choseong(*c),
            _ => None,
        }
    }

    fn single_modern_vowel(&self) -> Option<char> {
        match self.vowels {
            [c] => modern_jungseong(*c),
            _ => None,
        }
    }

    fn encode(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let modern_vowel = self.single_modern_vowel();
        let has_old_final = self.finals.iter().any(|c| modern_jongseong(*c).is_none());

        if let (Some(cho), Some(jung)) = (self.single_modern_initial(), modern_vowel) {
            // 현대 첫소리 + 현대 가운뎃소리 뒤에 받침 여럿 또는 옛 받침(`다ᇰ`, `가ᇰ`):
            // 앞부분은 현대 한글처럼 약자로 적되, 옛 자음자가 든 글자에서는 'ㅏ'를
            // 생략하는 약자(다·나·바…)를 쓰지 않는다 (제24항 `바ᄐᆞᆼ`→`^h<"4`).
            // ⠫(가)·⠇(사)는 'ㅏ'를 생략한 꼴이 아니므로 그대로 쓴다 (제24항 `가ᇰ`→`$"4`).
            let syllable =
                compose(&[self.initials[0], self.vowels[0]]).ok_or_else(|| unsupported(cho))?;
            let head = encode_korean_char(&KoreanChar::new(syllable)?)?;
            let mut initial = Vec::new();
            if cho != 'ㅇ' {
                initial_body(cho, &mut initial)?;
            }
            if has_old_final && jung == 'ㅏ' && head == initial {
                out.extend(initial);
                out.push(VOWEL_A);
            } else {
                out.extend(head);
            }
        } else if let Some(jung) = modern_vowel
            && let Some(jong) = match self.finals {
                [] => Some(None),
                [c] => modern_jongseong(*c).map(Some),
                _ => None,
            }
        {
            // 옛 첫소리 + 현대 가운뎃소리(+현대 받침 하나): 첫소리 뒤는 `ㅇ`으로
            // 시작하는 현대 음절처럼 적는다. 그래서 'ㅏ'가 생략되지 않는다 (제24항
            // `ᅀᅡ`→`".<`).
            encode_initials(self.initials, &mut out)?;
            let rest = crate::utils::build_char('ㅇ', jung, jong);
            out.extend(encode_korean_char(&KoreanChar::new(rest)?)?);
            return Ok(out);
        } else {
            encode_initials(self.initials, &mut out)?;
            for c in self.vowels {
                encode_jungseong_jamo(*c, &mut out)?;
            }
        }
        for c in self.finals {
            encode_jongseong_jamo(*c, &mut out)?;
        }
        Ok(out)
    }
}

/// 제19~27항 — 첫가끝으로 적은 옛한글 음절 하나를 자모 단위로 점역한다.
pub struct RuleOldHangulJamo;

impl BrailleRule for RuleOldHangulJamo {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn phase(&self) -> Phase {
        Phase::CoreEncoding
    }

    fn priority(&self) -> u16 {
        50
    }

    fn matches(&self, ctx: &RuleContext) -> bool {
        matches!(ctx.char_type, CharType::KoreanPart(c) if is_choseong(*c))
            && Syllable::parse(&ctx.word_chars[ctx.index..]).is_some()
    }

    fn apply(&self, ctx: &mut RuleContext) -> Result<RuleResult, String> {
        let Some(syllable) = Syllable::parse(&ctx.word_chars[ctx.index..]) else {
            return Ok(RuleResult::Skip);
        };
        let encoded = syllable.encode()?;
        ctx.emit_slice(&encoded);
        *ctx.skip_count = syllable.len() - 1;
        Ok(RuleResult::Consumed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::context::EncodingMode;

    fn unicode(text: &str, mode: Option<EncodingMode>) -> String {
        let options = crate::EncodeOptions {
            default_mode: mode,
            ..Default::default()
        };
        crate::encode_with_options(text, &options)
            .expect("old Hangul should encode")
            .iter()
            .map(|cell| crate::unicode::encode_unicode(*cell))
            .collect()
    }

    /// 규정 예시를 첫가끝 자모로 적은 입력. 기대값은 각 예시의 점자
    /// (`docs/2024 개정 한국 점자 규정.pdf`, 쪽수는 PDF 쪽(인쇄 쪽)).
    /// 자동 감지와 `middle_korean` 문맥 모두 같은 결과여야 한다.
    #[rstest::rstest]
    #[case::r19_auu("아\u{1140}\u{119E}", "⠣⠐⠨⠐⠼")] // 제19항 p20(14)
    #[case::r19_yeoui_gach("여\u{11EB}의 갗", "⠱⠐⠅⠺⠀⠫⠆")] // 제19항 p20(14)
    #[case::r19_yeogi("이\u{114C}\u{1165}긔", "⠕⠐⠙⠎⠈⠺")] // 제19항 p20(14)
    #[case::r19_gumbeong("굼버\u{11F0}", "⠈⠍⠢⠘⠎⠐⠲")] // 제19항 p20(14)
    #[case::r19_hunminjeongeum("훈민져\u{11F0}\u{1159}\u{1173}\u{11B7}", "⠚⠛⠑⠟⠨⠱⠐⠲⠐⠚⠪⠢")] // 제19항 p20(14)
    #[case::r19_hol_bae("호\u{11D9} 배", "⠚⠥⠂⠐⠴⠀⠘⠗")] // 제19항 p20(14)
    #[case::r20_honja("\u{1112}\u{119E}\u{112B}\u{119E}\u{1140}\u{1161}", "⠚⠐⠼⠐⠘⠶⠐⠼⠐⠨⠣")] // 제20항 p21(15) 제24항 p23(17)
    #[case::r20_ssangbieup("\u{112C}\u{1161}\u{11F0}", "⠐⠘⠘⠶⠣⠐⠲")] // 제20항 p21(15)
    #[case::r21_danani("다\u{1114}\u{119E}니라", "⠊⠐⠉⠉⠐⠼⠉⠕⠐⠣")] // 제21항 p21(15)
    #[case::r21_hayeogeum("\u{1112}\u{11A1}\u{1147}\u{1167}", "⠚⠐⠼⠗⠐⠛⠛⠱")] // 제21항 p21(15)
    #[case::r21_dorohyeo("도\u{1105}\u{119E}\u{1158}\u{1167}", "⠊⠥⠐⠐⠼⠐⠚⠚⠱")] // 제21항 p21(15)
    #[case::r22_bgeu("\u{111E}\u{1173}리더라", "⠐⠘⠈⠪⠐⠕⠊⠎⠐⠣")] // 제22항 p21(15)
    #[case::r22_bsa("\u{1121}\u{1161}호\u{1102}\u{119E}\u{11AB}", "⠐⠘⠠⠣⠚⠥⠉⠐⠼⠒")] // 제22항 p21(15)
    #[case::r22_bjak("\u{1127}\u{1161}\u{11A8}", "⠐⠘⠨⠣⠁")] // 제22항 p21(15)
    #[case::r22_bteo("\u{1129}\u{1165}디며", "⠐⠘⠓⠎⠊⠕⠑⠱")] // 제22항 p21(15)
    #[case::r22_bsgeum("\u{1122}\u{1173}\u{11B7}", "⠐⠘⠠⠈⠪⠢")] // 제22항 p21(15)
    #[case::r22_bsdae("\u{1123}\u{1162}", "⠐⠘⠠⠊⠗")] // 제22항 p21(15)
    #[case::r22_sgeo("\u{112D}\u{1165}디여", "⠐⠠⠈⠎⠊⠕⠱")] // 제22항 p21(15)
    #[case::r22_snahae("\u{112E}\u{1161}\u{1112}\u{11A1}", "⠐⠠⠉⠣⠚⠐⠼⠗")] // 제22항 p22(16)
    #[case::r22_sdal("\u{112F}\u{119E}\u{11AF}", "⠐⠠⠊⠐⠼⠂")] // 제22항 p22(16)
    #[case::r22_sbong("\u{1132}\u{1169}\u{11F0}나모", "⠐⠠⠘⠥⠐⠲⠉⠑⠥")] // 제22항 p22(16)
    #[case::r22_dagman_dalgs("\u{1103}\u{119E}\u{11B0}\u{11BA}\u{1123}\u{1162}", "⠊⠐⠼⠂⠁⠄⠐⠘⠠⠊⠗")] // 제22항 [다만] p22(16)
    #[case::r22_dagman_nalq("\u{1102}\u{119E}\u{11D9}", "⠉⠐⠼⠂⠐⠴")] // 제22항 [다만] p22(16)
    #[case::r24_saesam(
        "새\u{1140}\u{1161}\u{11B7}\u{1103}\u{119E}\u{112B}\u{1175}",
        "⠠⠗⠐⠨⠣⠢⠊⠐⠼⠐⠘⠶⠕"
    )] // 제24항 p23(17)
    #[case::r24_natnachi("나\u{11EB}나치", "⠉⠣⠐⠅⠉⠰⠕")] // 제24항 p23(17)
    #[case::r24_auirada("아\u{11EB}이라", "⠣⠐⠅⠕⠐⠣")] // 제24항 p23(17)
    #[case::r24_balbadang("밠바다\u{11F0}", "⠘⠂⠄⠘⠊⠣⠐⠲")] // 제24항 p23(17)
    #[case::r24_batang("바타\u{11F0}이니라", "⠘⠓⠣⠐⠲⠕⠉⠕⠐⠣")] // 제24항 p23(17)
    #[case::r24_gangmul("가\u{11F1}므리어나", "⠫⠐⠲⠄⠑⠪⠐⠕⠎⠉")] // 제24항 p23(17)
    #[case::r24_gatgaba("갓가\u{112B}\u{1161}", "⠫⠄⠫⠐⠘⠶⠣")] // 제24항 p23(17)
    #[case::r24_nireuba("니르\u{112B}\u{1161}다", "⠉⠕⠐⠪⠐⠘⠶⠣⠊")] // 제24항 p23(17)
    #[case::r24_daebat("대\u{112B}\u{1161}\u{11AE}", "⠊⠗⠐⠘⠶⠣⠔")] // 제24항 p23(17)
    #[case::r24_ssangsaeng("\u{1121}\u{1161}\u{11BC}\u{1109}\u{11A1}\u{11BC}", "⠐⠘⠠⠣⠶⠠⠐⠼⠗⠶")] // 제24항 p23(17)
    #[case::r24_gamdora("가\u{11DD}도라\u{1102}\u{119E}\u{11AF}", "⠫⠢⠄⠊⠥⠐⠣⠉⠐⠼⠂")] // 제24항 p23(17)
    #[case::r25_gaeul("\u{1100}\u{119E}\u{1140}\u{119E}\u{11AF}", "⠈⠐⠼⠐⠨⠐⠼⠂")] // 제25항 p23(17)
    #[case::r25_aemae(
        "\u{110B}\u{11A1}\u{1106}\u{11A1}\u{1112}\u{119E}\u{11AB}",
        "⠐⠼⠗⠑⠐⠼⠗⠚⠐⠼⠒"
    )] // 제25항 p23(17)
    #[case::r25_soegogi("\u{1109}\u{1188}고기", "⠠⠸⠬⠕⠈⠥⠈⠕")] // 제25항 p23(17)
    #[case::r25_jibgeowi("집거\u{110B}\u{1194}라", "⠨⠕⠃⠈⠎⠸⠩⠕⠐⠣")] // 제25항 p23(17)
    #[case::r25_chwihaya("술 \u{110E}\u{1194}\u{1112}\u{119E}야", "⠠⠯⠀⠰⠸⠩⠕⠚⠐⠼⠜")] // 제25항 p23(17)
    #[case::r27_gal("갈\u{302E}", "⠸⠂⠫⠂")] // 제27항 p24(18)
    #[case::r27_dol("돌\u{302F}", "⠸⠅⠊⠥⠂")] // 제27항 p24(18)
    #[case::r27_naratmal(
        "나랏\u{302E} 말\u{302F}\u{110A}\u{119E}미\u{302E}",
        "⠉⠸⠂⠐⠣⠄⠀⠸⠅⠑⠂⠠⠠⠐⠼⠸⠂⠑⠕"
    )] // 제27항 p24(18)
    fn encodes_regulation_examples(
        #[case] input: &str,
        #[case] expected: &str,
        #[values(None, Some(EncodingMode::MiddleKorean))] mode: Option<EncodingMode>,
    ) {
        assert_eq!(unicode(input, mode), expected);
    }

    /// NFD 로 분해된 현대 한글은 완성형과 똑같이 현대 한글로 점역한다
    /// (약자 포함: 제13~15항).
    #[rstest::rstest]
    #[case::hangeul("한글")]
    #[case::geot_eok("것억")]
    #[case::sentence("나는 학교에 갑니다.")]
    #[case::ssang("까치와 빵")]
    fn nfd_modern_hangul_matches_precomposed(#[case] precomposed: &str) {
        let mut decomposed = Vec::new();
        for c in precomposed.chars() {
            if is_precomposed(c) {
                decompose(c, &mut decomposed);
            } else {
                decomposed.push(c);
            }
        }
        let decomposed: String = decomposed.into_iter().collect();
        assert_ne!(decomposed, precomposed);
        assert_eq!(unicode(&decomposed, None), unicode(precomposed, None));
    }

    /// 제19항·제20항 옛 자음자표 — 첫소리 글자와 받침 글자.
    #[rstest::rstest]
    #[case::pansios_initial('\u{1140}', "⠐⠨")]
    #[case::yesieung_initial('\u{114C}', "⠐⠙")]
    #[case::yeorinhieuh_initial('\u{1159}', "⠐⠚")]
    #[case::kapyeounmieum_initial('\u{111D}', "⠐⠑⠶")]
    #[case::kapyeounpieup_initial('\u{112B}', "⠐⠘⠶")]
    #[case::kapyeounssangpieup_initial('\u{112C}', "⠐⠘⠘⠶")]
    #[case::kapyeounphieuph_initial('\u{1157}', "⠐⠙⠶")]
    #[case::kapyeounrieul_initial('\u{111B}', "⠐⠐⠶")]
    #[case::ssangnieun_initial('\u{1114}', "⠐⠉⠉")]
    #[case::ssangieung_initial('\u{1147}', "⠐⠛⠛")]
    #[case::ssanghieuh_initial('\u{1158}', "⠐⠚⠚")]
    #[case::pieup_kiyeok_initial('\u{111E}', "⠐⠘⠈")]
    #[case::pieup_tikeut_initial('\u{1120}', "⠐⠘⠊")]
    #[case::pieup_sios_initial('\u{1121}', "⠐⠘⠠")]
    #[case::pieup_cieuc_initial('\u{1127}', "⠐⠘⠨")]
    #[case::pieup_thieuth_initial('\u{1129}', "⠐⠘⠓")]
    #[case::pieup_sios_kiyeok_initial('\u{1122}', "⠐⠘⠠⠈")]
    #[case::pieup_sios_tikeut_initial('\u{1123}', "⠐⠘⠠⠊")]
    #[case::sios_kiyeok_initial('\u{112D}', "⠐⠠⠈")]
    #[case::sios_nieun_initial('\u{112E}', "⠐⠠⠉")]
    #[case::sios_tikeut_initial('\u{112F}', "⠐⠠⠊")]
    #[case::sios_pieup_initial('\u{1132}', "⠐⠠⠘")]
    #[case::sios_cieuc_initial('\u{1136}', "⠐⠠⠨")]
    fn encodes_old_initials(#[case] jamo: char, #[case] expected: &str) {
        let mut out = Vec::new();
        encode_choseong_jamo(jamo, &mut out).unwrap();
        let expected: Vec<u8> = cells(expected).collect();
        assert_eq!(out, expected);
    }

    /// 제19항·제20항 받침 글자, 제22항 [다만] 겹받침.
    #[rstest::rstest]
    #[case::pansios_final('\u{11EB}', "⠐⠅")]
    #[case::yesieung_final('\u{11F0}', "⠐⠲")]
    #[case::yeorinhieuh_final('\u{11F9}', "⠐⠴")]
    #[case::kapyeounmieum_final('\u{11E2}', "⠐⠢⠶")]
    #[case::kapyeounpieup_final('\u{11E6}', "⠐⠃⠶")]
    #[case::rieul_yeorinhieuh_final('\u{11D9}', "⠂⠐⠴")]
    #[case::rieul_kiyeok_sios_final('\u{11CC}', "⠂⠁⠄")]
    #[case::yesieung_sios_final('\u{11F1}', "⠐⠲⠄")]
    #[case::mieum_sios_final('\u{11DD}', "⠢⠄")]
    fn encodes_old_finals(#[case] jamo: char, #[case] expected: &str) {
        let mut out = Vec::new();
        encode_jongseong_jamo(jamo, &mut out).unwrap();
        let expected: Vec<u8> = cells(expected).collect();
        assert_eq!(out, expected);
    }

    /// 제25항 옛 모음자표.
    #[rstest::rstest]
    #[case::araea('\u{119E}', "⠐⠼")]
    #[case::araea_i('\u{11A1}', "⠐⠼⠗")]
    #[case::yo_ya('\u{1184}', "⠸⠬⠜")]
    #[case::yo_yae('\u{1185}', "⠸⠬⠜⠗")]
    #[case::yo_i('\u{1188}', "⠸⠬⠕")]
    #[case::yu_yeo('\u{1191}', "⠸⠩⠱")]
    #[case::yu_ye('\u{1192}', "⠸⠩⠌")]
    #[case::yu_i('\u{1194}', "⠸⠩⠕")]
    fn encodes_old_vowels(#[case] jamo: char, #[case] expected: &str) {
        let mut out = Vec::new();
        encode_jungseong_jamo(jamo, &mut out).unwrap();
        let expected: Vec<u8> = cells(expected).collect();
        assert_eq!(out, expected);
    }

    /// 규정에 점형이 없는 자모(치두음·정치음, 쌍아래아)는 추측하지 않고 오류를 낸다.
    #[rstest::rstest]
    #[case::chitueum_sios('\u{113C}')]
    #[case::ssangaraea('\u{11A2}')]
    fn rejects_jamo_without_a_regulation_cell(#[case] jamo: char) {
        let mut out = Vec::new();
        let initial = encode_choseong_jamo(jamo, &mut out);
        let vowel = encode_jungseong_jamo(jamo, &mut out);
        assert!(initial.is_err() && vowel.is_err());
    }

    #[rstest::rstest]
    #[case::modern_only("plain text 한글", "plain text 한글")]
    #[case::nfd_compose("\u{1112}\u{1161}\u{11AB}", "한")]
    #[case::precomposed_takes_old_final("다\u{11F0}", "\u{1103}\u{1161}\u{11F0}")]
    #[case::tone_mark_moves_before_syllable("갈\u{302E}", "\u{302E}갈")]
    #[case::tone_mark_after_old_syllable("\u{1109}\u{119E}\u{302F}", "\u{302F}\u{1109}\u{119E}")]
    #[case::lone_jamo_untouched("\u{1121}", "\u{1121}")]
    #[case::doubled_initial_is_tense("\u{1100}\u{1100}\u{1161}", "까")]
    #[case::old_cluster_kept("\u{1107}\u{1109}\u{1161}", "\u{1107}\u{1109}\u{1161}")]
    fn normalizes(#[case] input: &str, #[case] expected: &str) {
        assert_eq!(normalize(Cow::Borrowed(input)), expected);
    }

    /// 같은 글자를 자모 여럿으로 쳐도 한 코드 포인트로 친 글자와 같은 점자다.
    /// 합용병서 첫소리는 ⠐ 하나 뒤에 자음자를 차례로 적고(제22항), 겹받침은
    /// 받침 글자를 차례로 적으며(제22항 [다만] `ᄃᆞᆰᆺ`), 채움 문자는 점이 없다.
    #[rstest::rstest]
    #[case::pieup_sios("\u{1107}\u{1109}\u{1161}", "\u{1121}\u{1161}")]
    #[case::pieup_with_sios_kiyeok("\u{1107}\u{112D}\u{1173}\u{11B7}", "\u{1122}\u{1173}\u{11B7}")]
    #[case::ssangnieun("\u{1102}\u{1102}\u{119E}", "\u{1114}\u{119E}")]
    #[case::ssangkiyeok("\u{1100}\u{1100}\u{1161}", "까")]
    #[case::rieul_kiyeok_final("\u{1140}\u{1161}\u{11AF}\u{11A8}", "\u{1140}\u{1161}\u{11B0}")]
    #[case::choseong_filler("\u{115F}\u{119E}", "\u{110B}\u{119E}")]
    #[case::jungseong_filler("\u{1140}\u{1160}\u{1161}", "\u{1140}\u{1161}")]
    fn jamo_spellings_of_one_letter_agree(#[case] spelled: &str, #[case] letter: &str) {
        assert_eq!(unicode(spelled, None), unicode(letter, None));
    }

    /// 첫가끝 음절이 아닌 자리에서는 아무것도 적지 않고 다른 규칙에 넘긴다.
    #[test]
    fn apply_skips_where_no_old_syllable_starts() {
        let mut owned = crate::test_helpers::CtxOwned::for_text("가", false);
        let mut ctx = owned.ctx_at(0);
        let outcome = RuleOldHangulJamo.apply(&mut ctx).unwrap();
        assert!(matches!(outcome, RuleResult::Skip));
        assert!(owned.result.is_empty());
    }
}
