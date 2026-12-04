# 점사랑 (BrailleTransLibrary) 정답률 벤치마크

- 측정일: 2026-12-03
- 비교 기준: PDF 규정 (2024 개정 한국 점자 규정)
  - PDF 정답 = test_cases JSON 의 `unicode` 필드
  - 점사랑 결과 = test_cases JSON 의 `jeomsarang` 필드 (BrailleTransLibrary DLL 로 직접 점역)
- 비교 방식: 유니코드 문자열 동치. ASCII 공백은 점자 빈칸으로 맞추고, 입력 경계가 영문자이면 외곽 ⠴/⠲ 를 양쪽에서 뗀다 (three_way_bench 와 같은 기준).
- Skip 정책: LaTeX 변형, 빈 input, jeomsarang 키 없음, unicode 미정의 항목 제외

## 전체 요약

| 항목 | 값 |
|---|---:|
| 전체 testcase | 6247 |
| 측정 대상 | 5896 |
| 제외 (LaTeX) | 351 |
| 제외 (빈 input) | 0 |
| 제외 (jeomsarang 키 없음) | 0 |
| 제외 (unicode 없음) | 0 |
| **점사랑 PDF 정답 일치** | **1858 (31.51%)** |
| **점사랑 PDF 정답 불일치** | **4038 (68.49%)** |

> 참고 — braillify 의 PDF 정답 일치는 `cargo test --release -p braillify test_by_testcase` 로 본다 (`limitation` 항목 외 100%).

## 카테고리별

| 카테고리 | 전체 | 측정 | 일치 | 불일치 | 일치율 |
|---|---:|---:|---:|---:|---:|
| english/ | 3606 | 3606 | 340 | 3266 | 9.43% |
| korean/ | 1537 | 1526 | 1310 | 216 | 85.85% |
| math/ | 892 | 552 | 168 | 384 | 30.43% |
| science/ | 212 | 212 | 40 | 172 | 18.87% |

## 파일별 (상위 30개, 일치율 낮은 순)

| 파일 | 측정 | 일치 | 불일치 | 일치율 |
|---|---:|---:|---:|---:|
| english/rule_10_10_2.json | 20 | 0 | 20 | 0.00% |
| english/rule_10_10_3.json | 17 | 0 | 17 | 0.00% |
| english/rule_10_10_4.json | 19 | 0 | 19 | 0.00% |
| english/rule_10_10_5.json | 9 | 0 | 9 | 0.00% |
| english/rule_10_10_6.json | 7 | 0 | 7 | 0.00% |
| english/rule_10_10_7.json | 19 | 0 | 19 | 0.00% |
| english/rule_10_10_8.json | 12 | 0 | 12 | 0.00% |
| english/rule_10_10_9.json | 4 | 0 | 4 | 0.00% |
| english/rule_10_11_3.json | 10 | 0 | 10 | 0.00% |
| english/rule_10_11_6.json | 20 | 0 | 20 | 0.00% |
| english/rule_10_11_8.json | 8 | 0 | 8 | 0.00% |
| english/rule_10_11_9.json | 22 | 0 | 22 | 0.00% |
| english/rule_10_12_11.json | 4 | 0 | 4 | 0.00% |
| english/rule_10_12_14.json | 18 | 0 | 18 | 0.00% |
| english/rule_10_12_15.json | 5 | 0 | 5 | 0.00% |
| english/rule_10_12_17.json | 13 | 0 | 13 | 0.00% |
| english/rule_10_12_3.json | 12 | 0 | 12 | 0.00% |
| english/rule_10_13_1.json | 7 | 0 | 7 | 0.00% |
| english/rule_10_13_10.json | 4 | 0 | 4 | 0.00% |
| english/rule_10_13_11.json | 8 | 0 | 8 | 0.00% |
| english/rule_10_13_12.json | 18 | 0 | 18 | 0.00% |
| english/rule_10_13_3.json | 6 | 0 | 6 | 0.00% |
| english/rule_10_13_4.json | 4 | 0 | 4 | 0.00% |
| english/rule_10_13_5.json | 6 | 0 | 6 | 0.00% |
| english/rule_10_13_6.json | 2 | 0 | 2 | 0.00% |
| english/rule_10_13_7.json | 2 | 0 | 2 | 0.00% |
| english/rule_10_13_8.json | 4 | 0 | 4 | 0.00% |
| english/rule_10_13_9.json | 9 | 0 | 9 | 0.00% |
| english/rule_10_2_1.json | 24 | 0 | 24 | 0.00% |
| english/rule_10_2_2.json | 6 | 0 | 6 | 0.00% |

## 해석

이 측정은 점사랑 7.0 의 PDF 규정 준수도에 대한 객관적 지표이다.
일치하지 않는 testcase 는 점사랑 결과가 2024 개정 한국 점자 규정과 다르다는 의미이며,
braillify 의 정답성과는 무관하다 (braillify 알고리즘은 점사랑 결과를 참조하지 않는다 — AGENTS.md RED LINE).

상세 미스매치 목록은 [`JEOMSARANG_MISMATCHES.md`](./JEOMSARANG_MISMATCHES.md) 참고.
