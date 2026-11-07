import type { ParseResult } from '../lib/importer'

/**
 * Excel 工作簿 → 导入管线。
 *
 * 为什么单独一个模块：SheetJS 压缩后约 400 KB，静态打进主 bundle 会让
 * 不用 Excel 的用户白白多下载。放这里用动态 import，Vite 会把它拆成
 * 独立 chunk，只有真正选了 .xlsx 文件才会加载。
 *
 * 列约定与 CSV 完全一致（stem/optionA..F/answer/explanation/type 等），
 * 校验也走同一条 parseRows 管线，保证两种格式行为一致。
 */
export async function parseWorkbookFile(buffer: ArrayBuffer): Promise<ParseResult> {
  const XLSX = await import('xlsx')
  const workbook = XLSX.read(buffer, { type: 'array' })
  const sheetName = workbook.SheetNames[0]
  if (!sheetName) {
    return {
      bank: null,
      issues: [{ line: 1, field: 'file', message: 'Excel 文件里没有工作表' }],
      questionCount: 0,
    }
  }
  // header:1 → 二维数组；raw 值转字符串，数字答案（如 12）不会变成 12.00000001。
  const matrix = XLSX.utils.sheet_to_json<unknown[]>(workbook.Sheets[sheetName], {
    header: 1,
    blankrows: false,
    defval: '',
    raw: false,
  })
  if (matrix.length < 2) {
    return {
      bank: null,
      issues: [{ line: 1, field: 'file', message: 'Excel 至少需要表头 + 1 行数据' }],
      questionCount: 0,
    }
  }
  const headers = (matrix[0] as unknown[]).map((cell) => String(cell ?? '').trim())
  const rows = matrix
    .slice(1)
    .map((row) => (row as unknown[]).map((cell) => String(cell ?? '').trim()))
  const { parseRows } = await import('../lib/importer')
  return parseRows(headers, rows)
}
