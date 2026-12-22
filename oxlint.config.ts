import config from 'eslint-plugin-devup/oxlint-config'

export default {
  ...config,
  rules: {
    ...config.rules,
    // 타입 정보가 필요한 규칙인데 oxlint 의 JS 플러그인에는 타입 정보가 전달되지 않는다.
    'devup/ui/no-unknown-style-spread': 'off',
  },
  ignorePatterns: [
    ...(config.ignorePatterns ?? []),
    'scripts/**',
    'test_cases/**',
  ],
}
