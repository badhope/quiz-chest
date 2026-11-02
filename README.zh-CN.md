# 题匣 · QuizChest

**真正属于你自己的本地题库。**

导入自有题库，离线练习、限时模拟考、错题重练、查看学习曲线——不注册、不联网、不上传。

[English](README.md) · [简体中文](README.zh-CN.md)

<p align="center">
  <img src="docs/screenshots/home.webp" alt="题匣首页" width="900">
</p>

## 它能做什么

题匣只围绕一件事设计：**题库不该被困在别人的平台里。** 你给一份 JSON 或 CSV，
一秒内变成可练、可考、可统计的完整题库，数据始终留在本机。

| | |
| --- | --- |
| **导入格式够宽容** | 支持 JSON、CSV 与可移植的 `.tiyu.json` 题库包；逐题校验，确认后才入库。 |
| **三条找题路径** | 跟目标路线走、按领域逐层钻取，或交给策略自动配题。 |
| **完整练习闭环** | 单选、多选、判断；练习模式即时批改，考试模式倒计时并到时自动交卷。 |
| **做错的题不会丢** | 答错自动进错题本，错题重练答对后自动移出。 |
| **数据能说明问题** | 连续打卡、正确率走势、领域分布与近 7 天作答量。 |
| **一套代码跑三端** | Web/PWA、桌面端（Tauri 2）、安卓（Capacitor 8），共用同一份数据模型。 |

## 界面截图

<table>
<tr>
<td width="50%"><img src="docs/screenshots/catalog.webp" alt="题库总览"><br><sub><b>题库总览</b> — 领域树、学段筛选、题库卡片</sub></td>
<td width="50%"><img src="docs/screenshots/practice.webp" alt="答题页面"><br><sub><b>答题</b> — 即时判分并展示解析</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/stats.webp" alt="学习统计"><br><sub><b>学习统计</b> — 作答量、正确率走势、领域分布</sub></td>
<td width="50%"><img src="docs/screenshots/settings.webp" alt="设置与备份"><br><sub><b>设置与备份</b> — 完整备份、恢复与偏好设置</sub></td>
</tr>
</table>

## 快速开始

需要 **Node 20.19+ 或 22.12+**，包管理器使用 **pnpm**。

```bash
pnpm install
pnpm dev          # http://localhost:5173
pnpm build        # 生产构建，含 PWA manifest 与 Service Worker
pnpm preview      # 预览 dist/，http://localhost:4173
```

### 三端构建

```bash
pnpm build                  # Web / PWA，把 dist/ 部署到任意静态托管
pnpm desktop:build          # 桌面安装包，需要 Rust 与 MSVC
pnpm build:native && npx cap sync android   # 再在 android/ 里用 Gradle 构建
```

原生壳使用 hash 路由并关闭 Service Worker，Web 构建使用浏览器 history 路由。
两者读写同一套 `localStorage` 结构。

## 导入格式

最快的方式是只写 5 个必需列的 CSV：

```csv
title,stem,optionA,optionB,optionC,optionD,answer,explanation,type
小学数学,一个数的 3 倍减去 12 等于 18，这个数是多少,8,10,12,14,B,设该数为 x，则 3x - 12 = 18,single
小学数学,下列哪些是偶数,1,2,3,4,B;D,能被 2 整除的整数是偶数,multiple
```

答案支持 `B`、`BC`、`B;D`、`B,D`、`B、D`、`B/D`，也支持从 1 开始的下标如 `1,3`。
必填列只有 `stem`、`optionA`、`optionB`、`answer`、`explanation`。

完整字段说明见 [docs/IMPORT_FORMAT.md](docs/IMPORT_FORMAT.md)。

## 你的数据在哪

全部保存在 `localStorage` 的 `tiyu-store-v1` 键下：导入的题库、错题、收藏、
练习记录与设置。应用内没有任何网络请求代码——没有 `fetch`、没有埋点、没有同步。

**清理浏览器数据前请先备份。** 设置页的「完整备份与恢复」会导出一个 JSON 文件，
包含全部题库、错题、收藏、练习记录、组卷历史与设置；在任意设备导入即可完整还原。

存储异常被显式处理：浏览器禁用存储或配额耗尽时，题匣会用内存维持本次会话可用，
并提示你导出数据，而不是静默丢数据。

## 内置示例内容

应用自带 7 个领域、20 个学段、32 个题库、195 道题，**仅用于演示产品结构**。
每个示例题库都带标注且只有 6–7 题，不是备考材料。可在设置中隐藏后导入自己的题库。

当前版本有意不包含账号体系、云端同步、后台管理与在线题库服务。

## 架构

```
src/
├─ data/        分类体系、示例题库、题目种子
├─ lib/         判分、统计、存储、导入导出、策略、组卷
├─ hooks/       会话状态、计时器、品牌、Service Worker、存储健康
├─ store/       Zustand + persist，带版本迁移
├─ components/  布局、答题器、图表、基础 UI
├─ pages/       路由页面
└─ styles/      设计变量、布局、页面与练习样式
```

几个值得知道的设计取舍：

- **逻辑与渲染分离。** 所有会话规则集中在 `usePracticeSession`，
  `PracticeRunner` 只负责把状态映射成界面，因此练习流程可以在无浏览器环境下单测。
- **存储天然容错。** `src/lib/storage.ts` 包住 `localStorage`，检测配额溢出并降级到内存。
- **故障被隔离。** 路由级 `ErrorBoundary` 保证单个页面崩了不会拖垮整个外壳。
- **图表懒加载。** ECharts 只在 `/stats` 加载，首屏包体保持在 gzip 约 138 kB。

## 质量门禁

```bash
pnpm check
```

依次执行：版本一致性 → TypeScript → ESLint → Vitest → 生产构建。测试覆盖题库完整性、
判分、会话统计、策略配题、导入导出往返、CSV 导出、存储降级与练习组件行为。

## 项目管理

- 版本号：遵循 [SemVer](https://semver.org/lang/zh-CN/)，唯一来源为 `package.json`，
  由 `scripts/sync-version.mjs` 传播到各构建清单。
- 变更历史：[CHANGELOG.md](CHANGELOG.md)。
- 发布流程：[docs/RELEASING.md](docs/RELEASING.md)。
- 贡献指南：[CONTRIBUTING.md](CONTRIBUTING.md)。
- 安全策略：[SECURITY.md](SECURITY.md)。

## 许可证

[MIT](LICENSE)
