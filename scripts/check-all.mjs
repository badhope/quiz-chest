import { spawnSync } from 'node:child_process'

/**
 * 统一质量门禁。顺序有意设计：越便宜、越早能抓到问题的检查越靠前，
 * 失败即中止，避免在脏构建上浪费后续步骤。
 */
const steps = [
  ['version', 'node', ['scripts/sync-version.mjs', 'check']],
  ['typecheck', 'npx', ['tsc', '-b', '--pretty', 'false']],
  ['lint', 'npx', ['eslint', '.']],
  ['test', 'npx', ['vitest', 'run']],
  ['build', 'npm', ['run', 'build']],
]

let failed = false
for (const [name, cmd, args] of steps) {
  process.stdout.write(`\n=== ${name} ===\n`)
  const result = spawnSync(cmd, args, { stdio: 'inherit', shell: true })
  if (result.status !== 0) {
    failed = true
    process.stdout.write(`\n${name} FAILED (exit ${result.status})\n`)
    break
  }
}
if (failed) process.exit(1)
process.stdout.write('\nAll checks passed.\n')
