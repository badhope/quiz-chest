import type { QuestionSeed } from './types'

/** 判分模式，与 `src/lib/quiz.ts` 的 SessionMode 保持同源。 */
export type RecordMode = 'practice' | 'exam' | 'review'

/**
 * 数据记录类型。
 *
 * 这些类型同时是三层的数据契约：SQLite 表结构（`src-tauri/src/db.rs`）、
 * IndexedDB 对象仓库（`src/services/repository.ts`）与前端状态
 * （`src/store/useAppStore.ts`）。任何一层改字段，其余两层必须同步。
 *
 * 所有时间戳均为毫秒级 epoch，所有 ID 均为字符串，避免跨端序列化差异。
 */

export interface ImportedBank {
  id: string
  title: string
  subtitle: string
  description: string
  exam: string
  icon: string
  accent: string
  level: '入门' | '进阶' | '挑战'
  durationMin: number
  tags: string[]
  importedAt: number
  questions: QuestionSeed[]
}

export interface WrongEntry {
  questionId: string
  collectionId: string
  wrongCount: number
  lastWrongAt: number
  lastSelection: number[]
}

export interface HistoryEntry {
  id: string
  mode: RecordMode
  collectionId: string
  collectionTitle: string
  domainId?: string
  answered: number
  correct: number
  wrong: number
  skipped: number
  total: number
  accuracy: number
  durationSec: number
  finishedAt: number
  dateKey: string
}

export interface PaperRecord {
  id: string
  title: string
  collectionIds: string[]
  count: number
  durationMin: number
  order: 'random' | 'sequence'
  createdAt: number
}

export interface DailyStat {
  date: string
  answered: number
  correct: number
}

export interface AppSettings {
  theme: 'light' | 'dark'
  fontScale: 'normal' | 'large'
  autoNext: boolean
  showSampleBanks: boolean
}

/** 数据库中的完整状态，用于启动加载与整库替换。 */
export interface DataSnapshot {
  settings: AppSettings
  favorites: string[]
  wrongBook: Record<string, WrongEntry>
  history: HistoryEntry[]
  daily: Record<string, DailyStat>
  lastCollectionId: string | null
  banks: ImportedBank[]
  papers: PaperRecord[]
}
