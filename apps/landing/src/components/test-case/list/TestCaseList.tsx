import { Box, Grid, Text } from '@devup-ui/react'

import { MIDDLE_KOREAN_FONT_FAMILY } from '@/constants/font'
import { TestStatus } from '@/types'

import { LatexText } from '../LatexText'
import TestCaseCircle from '../TestCaseCircle'
import { TestCaseDisplayBoundary } from '../TestCaseDisplayBoundary'

/**
 * 경쟁 점역기 결과는 정답과 다를 때만 행에 실린다(`competitor_row`). 일치하면
 * 정답을, 불일치인데 비어 있으면 점역하지 못한 것으로 보여 준다.
 */
function competitorText(value: string, isSuccess: boolean, expected: string) {
  if (isSuccess) return expected
  return value || '(빈 결과)'
}

export function TestCaseList({ results }: { results: TestStatus[6] }) {
  return (
    <Grid gap="8px" gridTemplateColumns="repeat(auto-fill, minmax(16px, 1fr))">
      {results.map(
        (
          [
            text,
            note,
            expected,
            actual,
            isSuccess,
            world,
            worldIsSuccess,
            jeomsarang,
            jeomsarangIsSuccess,
          ],
          index,
        ) => {
          const testCaseKey = [
            text,
            note ?? '',
            expected,
            actual,
            world,
            jeomsarang,
            index,
          ].join('::')

          return (
            <TestCaseDisplayBoundary
              key={testCaseKey}
              option="failedOnly"
              value={Number(!isSuccess)}
            >
              <TestCaseCircle isSuccess={isSuccess}>
                <Box
                  maxW="min(400px, calc(100vw - 32px))"
                  minW="240px"
                  whiteSpace="pre-wrap"
                  wordBreak="break-all"
                >
                  <Text
                    color="#FFF"
                    fontFamily={MIDDLE_KOREAN_FONT_FAMILY}
                    typography="body"
                  >
                    <LatexText>{text}</LatexText>
                    {note ? ` (${note})` : null}
                    <br />
                    정답 : <Text wordBreak="break-all">{expected}</Text>
                    <br />
                    결과 : <Text wordBreak="break-all">{actual}</Text>
                    <br />
                    {isSuccess ? '✅ 테스트 성공' : '❌ 테스트 실패'}
                    <br />
                    점자세상 :{' '}
                    <Text wordBreak="break-all">
                      {competitorText(world, worldIsSuccess, expected)}
                    </Text>{' '}
                    {worldIsSuccess ? '✅' : '❌'}
                    <br />
                    점사랑 :{' '}
                    <Text wordBreak="break-all">
                      {competitorText(
                        jeomsarang,
                        jeomsarangIsSuccess,
                        expected,
                      )}
                    </Text>{' '}
                    {jeomsarangIsSuccess ? '✅' : '❌'}
                  </Text>
                </Box>
              </TestCaseCircle>
            </TestCaseDisplayBoundary>
          )
        },
      )}
    </Grid>
  )
}
