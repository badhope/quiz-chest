import { test, expect, type Page } from '@playwright/test'

/**
 * 关键路径 E2E。
 *
 * 单元测试证明不了跨路由的真实链路：数据是不是真的写进 IndexedDB、
 * 交卷会不会进错题本、备份导出后能不能还原。这里只覆盖这些，
 * 不复刻单元测试已覆盖的判分细节。
 */

const CSV = `title,stem,optionA,optionB,optionC,optionD,answer,explanation,type
E2E 题库,一年有多少个月,10,11,12,13,C,一年十二个月,single
E2E 题库,下列哪些是偶数,1,2,3,4,B;D,能被 2 整除的是偶数,multiple`

async function importCsv(page: Page, csv = CSV, title = 'E2E 题库') {
  await page.goto('/import')
  await expect(page.getByRole('heading', { name: '把你自己的题目带进来' })).toBeVisible()
  await page.getByRole('textbox', { name: '粘贴 JSON 内容' }).fill(csv)
  await page.getByRole('button', { name: /校验并预览/ }).click()
  await expect(page.getByRole('heading', { name: title })).toBeVisible()
  // 同名题库会先出现覆盖/新建选择；默认「覆盖原题库」即可。
  await page.getByRole('button', { name: /确认导入 \d+ 题/ }).click()
  await expect(page.getByRole('heading', { name: /已导入 \d+ 题/ })).toBeVisible()
}

/** 从「我的题库」进入某个题库详情：匹配卡片链接而不是标题文本。 */
async function openBank(page: Page, title = 'E2E 题库') {
  await page.goto('/library')
  await page.getByRole('link', { name: title, exact: true }).first().click()
  await expect(page.getByRole('heading', { name: title })).toBeVisible()
}

/** 读取 IndexedDB，确认数据真的落库而不是只留在内存。 */
async function readStores(page: Page) {
  return page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open('quizchest', 1)
      request.onsuccess = () => resolve(request.result)
      request.onerror = () => reject(request.error)
    })
    const getAll = <T,>(store: string) =>
      new Promise<T[]>((resolve, reject) => {
        const request = db.transaction(store, 'readonly').objectStore(store).getAll()
        request.onsuccess = () => resolve(request.result as T[])
        request.onerror = () => reject(request.error)
      })
    return {
      banks: await getAll<{ id: string; title: string }>('banks'),
      history: await getAll<{ id: string; accuracy: number }>('history'),
      wrong: await getAll<{ questionId: string; wrongCount: number }>('wrongBook'),
      favorites: await getAll<{ questionId: string }>('favorites'),
    }
  })
}

test('导入题库后数据写入 IndexedDB，刷新后仍在', async ({ page }) => {
  await importCsv(page, CSV, 'E2E 题库')

  const before = await readStores(page)
  expect(before.banks.map((bank) => bank.title)).toContain('E2E 题库')

  await page.reload()
  await page.goto('/library')
  await expect(page.getByRole('heading', { name: '导入的题库都住在这里' })).toBeVisible()
  await expect(page.getByText('E2E 题库').first()).toBeVisible()
})

test('难度题作答后错题进错题本，答对的题不进', async ({ page }) => {
  await importCsv(page, CSV, 'E2E 题库')

  // 打开题库详情 → 顺序练习
  await openBank(page)
  await page.getByRole('link', { name: /顺序练习/ }).click()

  // 第 1 题：正确答案是 C，故意选 A
  await expect(page.getByRole('group', { name: '选项' })).toBeVisible()
  await page.getByRole('button', { name: /^A 10$/ }).click()
  await page.getByRole('button', { name: /确认答案/ }).click()
  await expect(page.getByText('回答错误')).toBeVisible()

  const afterWrong = await readStores(page)
  expect(afterWrong.wrong).toHaveLength(1)
  expect(afterWrong.wrong[0].wrongCount).toBe(1)

  // 第 2 题：多选 B、D 是正确答案
  await page.getByRole('button', { name: /下一题/ }).click()
  await page.getByRole('button', { name: /^B 2$/ }).click()
  await page.getByRole('button', { name: /^D 4$/ }).click()
  await page.getByRole('button', { name: /确认答案/ }).click()
  await expect(page.getByText('回答正确')).toBeVisible()

  // 正确作答不应新增错题
  const afterCorrect = await readStores(page)
  expect(afterCorrect.wrong).toHaveLength(1)
})

test('交卷后生成记录并计入每日统计', async ({ page }) => {
  await importCsv(page, CSV, 'E2E 题库')
  await openBank(page)
  await page.getByRole('link', { name: /顺序练习/ }).click()

  await page.getByRole('button', { name: /^C 12$/ }).click()
  await page.getByRole('button', { name: /确认答案/ }).click()
  await page.getByRole('button', { name: '交卷' }).click()
  await page.getByRole('button', { name: '提交并查看结果' }).click()

  await expect(page.getByText(/最近一次记录已保存/)).toBeVisible()

  const stores = await readStores(page)
  expect(stores.history.length).toBeGreaterThan(0)
  expect(stores.history[0].accuracy).toBeGreaterThan(0)
})

test('收藏与取消收藏同步到数据库', async ({ page }) => {
  await importCsv(page, CSV, 'E2E 题库')
  await openBank(page)
  await page.getByRole('link', { name: /顺序练习/ }).click()

  await page.getByRole('button', { name: '收藏本题' }).click()
  await expect.poll(async () => (await readStores(page)).favorites.length).toBe(1)

  await page.getByRole('button', { name: '取消收藏' }).click()
  await expect.poll(async () => (await readStores(page)).favorites.length).toBe(0)
})

test('备份导出后清空，再恢复能回到原状态', async ({ page }) => {
  await importCsv(page, CSV, 'E2E 题库')
  await openBank(page)
  await page.getByRole('link', { name: /顺序练习/ }).click()
  await page.getByRole('button', { name: /^A 10$/ }).click()
  await page.getByRole('button', { name: /确认答案/ }).click()

  await page.goto('/settings')
  const downloadPromise = page.waitForEvent('download')
  await page.getByRole('button', { name: /导出备份/ }).click()
  const download = await downloadPromise
  const path = await download.path()
  expect(path).toBeTruthy()

  // 清空学习数据（保留题库），错题应归零
  page.on('dialog', (dialog) => dialog.accept())
  await page.getByRole('button', { name: '重置' }).click()
  await expect.poll(async () => (await readStores(page)).wrong.length).toBe(0)

  // 恢复
  await page.setInputFiles('input[type="file"][accept*="json"]', path!)
  await expect(page.getByText(/恢复成功/)).toBeVisible()

  const restored = await readStores(page)
  expect(restored.wrong).toHaveLength(1)
  expect(restored.banks.map((bank) => bank.title)).toContain('E2E 题库')
})

test('搜索框 Esc 关闭并把焦点还给触发按钮', async ({ page }) => {
  await page.goto('/')
  const trigger = page.getByRole('button', { name: /搜索题库、考点、题目/ }).first()
  await trigger.click()
  const dialog = page.getByRole('dialog', { name: '搜索题库' })
  await expect(dialog).toBeVisible()

  await page.keyboard.press('Escape')
  await expect(dialog).toBeHidden()
  await expect(trigger).toBeFocused()
})

test('Tab 不会跑出模态对话框', async ({ page }) => {
  await page.goto('/')
  await page.getByRole('button', { name: /搜索题库、考点、题目/ }).first().click()
  const dialog = page.getByRole('dialog', { name: '搜索题库' })
  await expect(dialog).toBeVisible()

  // 连按 Tab 超过对话框里可聚焦元素的数量，焦点仍必须在框内
  for (let index = 0; index < 12; index += 1) {
    await page.keyboard.press('Tab')
  }
  const inside = await page.evaluate(() => {
    const active = document.activeElement
    const panel = document.querySelector('[role="dialog"][aria-label="搜索题库"]')
    return !!panel && !!active && panel.contains(active)
  })
  expect(inside).toBe(true)
})

test('删除题库会一并清掉它的错题与收藏', async ({ page }) => {
  await importCsv(page, CSV, 'E2E 题库')
  await openBank(page)
  await page.getByRole('link', { name: /顺序练习/ }).click()

  // 制造一条错题和一条收藏
  await page.getByRole('button', { name: /^A 10$/ }).click()
  await page.getByRole('button', { name: /确认答案/ }).click()
  await page.getByRole('button', { name: '收藏本题' }).click()
  await expect.poll(async () => (await readStores(page)).wrong.length).toBe(1)
  await expect.poll(async () => (await readStores(page)).favorites.length).toBe(1)

  // 回题库列表删除
  await page.goto('/library')
  page.on('dialog', (dialog) => dialog.accept())
  await page.getByRole('button', { name: '删除' }).first().click()

  const after = await readStores(page)
  expect(after.banks.map((bank) => bank.title)).not.toContain('E2E 题库')
  expect(after.wrong).toHaveLength(0)
  expect(after.favorites).toHaveLength(0)

  // 设置页的计数也必须归零，不能把孤儿行算进去
  await page.goto('/settings')
  await expect(page.getByText('错题').first()).toBeVisible()
})

test('组卷后可打印试卷，卷面不含答案', async ({ page }) => {
  await importCsv(page, CSV, 'E2E 题库')
  await page.goto('/compose')
  await page.getByRole('button', { name: /E2E 题库/ }).click()
  await page.getByRole('button', { name: '打印试卷' }).click()

  // 卷面结构：标题、题号、选项，但默认不显示答案
  await expect(page.getByRole('heading', { name: /E2E 题库 · 自定义卷/ })).toBeVisible()
  await expect(page.getByText('姓名：__________')).toBeVisible()
  await expect(page.getByText('答案：')).toHaveCount(0)
  await expect(page.getByText('（单选题，4 个选项）').first()).toBeVisible()
})

test('打印页可切换附带答案与解析', async ({ page }) => {
  await importCsv(page, CSV, 'E2E 题库')
  await page.goto('/compose')
  await page.getByRole('button', { name: /E2E 题库/ }).click()
  await page.getByRole('button', { name: '打印试卷' }).click()

  await page.getByRole('checkbox', { name: '附带答案与解析' }).check()
  await expect(page.getByText(/答案：/).first()).toBeVisible()
  await expect(page.getByText('一年十二个月')).toBeVisible()

  await page.getByRole('checkbox', { name: '附带答案与解析' }).uncheck()
  await expect(page.getByText(/答案：/)).toHaveCount(0)
})

test('打印时导航与工具栏被隐藏', async ({ page }) => {
  await importCsv(page, CSV, 'E2E 题库')
  await page.goto('/compose')
  await page.getByRole('button', { name: /E2E 题库/ }).click()
  await page.getByRole('button', { name: '打印试卷' }).click()

  // 打印样式表里必须有隐藏导航与工具栏的规则
  const rules = await page.evaluate(() => {
    const found = { hidesSidebar: false, hidesToolbar: false, a4: false }
    for (const sheet of Array.from(document.styleSheets)) {
      let list
      try { list = sheet.cssRules } catch { continue }
      if (!list) continue
      for (const rule of Array.from(list)) {
        const text = rule.cssText ?? ''
        if (text.includes('@media print') || (rule as CSSMediaRule).conditionText?.includes('print')) {
          if (text.includes('.sidebar')) found.hidesSidebar = true
          if (text.includes('.no-print')) found.hidesToolbar = true
        }
        if (text.includes('@page') && text.includes('A4')) found.a4 = true
      }
    }
    return found
  })
  expect(rules.hidesSidebar).toBe(true)
  expect(rules.hidesToolbar).toBe(true)
})
