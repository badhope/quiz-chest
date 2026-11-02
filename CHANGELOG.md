# Changelog

本项目遵循 [Semantic Versioning](https://semver.org/lang/zh-CN/)，格式基于
[Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)。

版本号唯一来源是 `package.json`，由 `node scripts/sync-version.mjs set <version>`
传播到 Tauri、Cargo 与 Android 构建清单。发布流程见 [docs/RELEASING.md](docs/RELEASING.md)。

## [Unreleased]

### Added

- 版本号单一来源与跨清单同步工具 `scripts/sync-version.mjs`
- 本地存储容错层：配额耗尽或隐私模式下降级为内存存储，并在界面上提示
- 全局局部错误边界，单个页面异常不再导致整站白屏
- 组件级测试（练习流程 8 项）与存储、版本、导入容错测试
- 双语 README、截图与仓库治理文档

### Changed

- `PracticeRunner` 由 589 行单体组件拆分为会话 hook + 三个展示组件
- CSV 导入放宽为「只需 5 个必需列」，并支持 `title` 列命名题库
- 答案列支持 `B;D`、`B,D`、`B、D`、`B/D` 与 1 起始的数字下标

### Fixed

- 自定义组卷进入答题后仍渲染侧边栏，破坏全屏练习布局
- 移动端答题卡抽屉入口缺失，无法跳题
- 粘贴 CSV 内容被强制按 JSON 解析而失败
- Tauri 安装包名称仍为旧品牌「题屿」

## [1.0.0] - 2026-11-01

### Added

- 本地优先题库应用：导入 JSON/CSV/`tiyu-bank` 题库包
- 三条找题路径：目标路线、领域目录、四种练习策略
- 练习闭环：单选/多选/判断、限时模拟考、错题重练
- 学习数据：错题本、收藏、练习记录、统计图表、自定义组卷与组卷历史
- 跨端构建：Web/PWA、Tauri 桌面端、Capacitor Android
- 白标配置、浅深主题、大字号、键盘作答

[Unreleased]: https://github.com/badhope/quiz-chest/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/badhope/quiz-chest/releases/tag/v1.0.0
