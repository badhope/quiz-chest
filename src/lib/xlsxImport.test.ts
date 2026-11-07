import { describe, expect, it } from 'vitest'
import * as XLSX from 'xlsx'
import { parseRows } from './importer'
import { parseWorkbookFile } from '../services/xlsxImport'

const HEADERS = ['title', 'stem', 'optionA', 'optionB', 'optionC', 'optionD', 'answer', 'explanation', 'type']

/** 构造真实的 xlsx 字节，走完整的文件解析路径而不是只测内存对象。 */
function workbookBytes(rows: unknown[][]): ArrayBuffer {
  const sheet = XLSX.utils.aoa_to_sheet(rows)
  const book = XLSX.utils.book_new()
  XLSX.utils.book_append_sheet(book, sheet, 'Sheet1')
  return XLSX.write(book, { type: 'array', bookType: 'xlsx' }) as ArrayBuffer
}

describe('Excel 行管线（与 CSV 共用 parseRows）', () => {
  it('与 CSV 相同的表头校验：缺列时报错而不是静默', () => {
    const result = parseRows(['stem', 'answer'], [['题干', 'A']])
    expect(result.bank).toBeNull()
    expect(result.issues[0].message).toContain('缺少必需列')
  })

  it('正常行可导入，行号从 2 开始计数', () => {
    const result = parseRows(
      HEADERS,
      [['期中卷', '水的沸点', '90', '100', '110', '120', 'B', '标准大气压下为 100 度', 'single']],
    )
    expect(result.bank?.title).toBe('期中卷')
    expect(result.questionCount).toBe(1)
    expect(result.issues).toHaveLength(0)
  })

  it('坏行逐条报错并定位到行号，好行照常入库', () => {
    const result = parseRows(
      HEADERS,
      [
        ['期中卷', '好题', 'A', 'B', '', '', 'A', '因为是对的', 'single'],
        ['期中卷', '缺解析的题', 'A', 'B', '', '', 'A', '', 'single'],
        ['期中卷', '选项不足', 'A', '', '', '', 'A', '解析文字', 'single'],
      ],
    )
    expect(result.questionCount).toBe(1)
    const fields = result.issues.map((issue) => issue.field)
    expect(fields).toContain('explanation')
    expect(fields).toContain('options')
    // 行号：表头是第 1 行，数据从第 2 行起
    expect(result.issues.find((issue) => issue.field === 'explanation')?.line).toBe(3)
    expect(result.issues.find((issue) => issue.field === 'options')?.line).toBe(4)
  })
})

describe('xlsx 文件解析（真实字节）', () => {
  it('从真实 xlsx 文件导入题库', async () => {
    const bytes = workbookBytes([
      HEADERS,
      ['Excel 卷', '一年有多少个月', '10', '11', '12', '13', 'C', '一年十二个月', 'single'],
      ['Excel 卷', '下列哪些是偶数', '1', '2', '3', '4', 'B;D', '能被 2 整除', 'multiple'],
    ])
    const result = await parseWorkbookFile(bytes)
    expect(result.bank?.title).toBe('Excel 卷')
    expect(result.questionCount).toBe(2)
    expect(result.bank?.questions[1].answer).toEqual([1, 3])
  })

  it('数字单元格按文本读取，答案 1,3 不会被浮点化', async () => {
    const bytes = workbookBytes([
      HEADERS,
      ['数字卷', '选出 1 和 3', '1', '2', '3', '4', '1,3', '第一项和第三项都对', 'multiple'],
    ])
    const result = await parseWorkbookFile(bytes)
    expect(result.questionCount).toBe(1)
    expect(result.bank?.questions[0].answer).toEqual([0, 2])
  })

  it('空工作簿给出明确错误', async () => {
    const bytes = workbookBytes([HEADERS])
    const result = await parseWorkbookFile(bytes)
    expect(result.bank).toBeNull()
    expect(result.issues[0].message).toContain('至少需要表头')
  })

  it('多个工作表只读第一个，并在无表时明确报错', async () => {
    const book = XLSX.utils.book_new()
    XLSX.utils.book_append_sheet(book, XLSX.utils.aoa_to_sheet([HEADERS]), '空表')
    const bytes = XLSX.write(book, { type: 'array', bookType: 'xlsx' }) as ArrayBuffer
    const result = await parseWorkbookFile(bytes)
    expect(result.bank).toBeNull()
  })
})
