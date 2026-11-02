import { create } from 'zustand'
import { persist, createJSONStorage } from 'zustand/middleware'
import type { SessionMode } from '../lib/quiz'
import type { QuestionSeed } from '../data/types'
import { resilientStorage } from '../lib/storage'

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
  mode: SessionMode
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

interface AppState {
  settings: AppSettings
  favorites: string[]
  wrongBook: Record<string, WrongEntry>
  history: HistoryEntry[]
  daily: Record<string, DailyStat>
  lastCollectionId: string | null
  banks: ImportedBank[]
  banksVersion: number
  setTheme: (theme: AppSettings['theme']) => void
  toggleTheme: () => void
  setFontScale: (scale: AppSettings['fontScale']) => void
  setAutoNext: (value: boolean) => void
  setShowSampleBanks: (value: boolean) => void
  toggleFavorite: (questionId: string) => void
  clearFavorites: () => void
  recordWrong: (entry: Omit<WrongEntry, 'wrongCount' | 'lastWrongAt'>) => void
  removeWrong: (questionId: string) => void
  clearWrongBook: () => void
  addHistory: (entry: HistoryEntry) => void
  clearHistory: () => void
  setLastCollection: (collectionId: string) => void
  addBank: (bank: ImportedBank) => void
  removeBank: (bankId: string) => void
  papers: PaperRecord[]
  addPaper: (paper: PaperRecord) => void
  removePaper: (paperId: string) => void
  resetProgress: () => void
  /**
   * 用备份包整体替换本机数据。
   * 这是一次性全量覆盖，调用方必须先向用户确认。
   */
  restoreBackup: (data: {
    settings: AppSettings
    favorites: string[]
    wrongBook: Record<string, WrongEntry>
    history: HistoryEntry[]
    daily: Record<string, DailyStat>
    banks: ImportedBank[]
    papers: PaperRecord[]
  }) => void
}

const initialSettings: AppSettings = {
  theme: 'light',
  fontScale: 'normal',
  autoNext: false,
  showSampleBanks: true,
}

export const useAppStore = create<AppState>()(
  persist(
    (set) => ({
      settings: initialSettings,
      favorites: [],
      wrongBook: {},
      history: [],
      daily: {},
      lastCollectionId: null,
      banks: [],
      banksVersion: 0,
      papers: [],

      setTheme: (theme) => set((state) => ({ settings: { ...state.settings, theme } })),
      toggleTheme: () =>
        set((state) => ({
          settings: {
            ...state.settings,
            theme: state.settings.theme === 'light' ? 'dark' : 'light',
          },
        })),
      setFontScale: (fontScale) =>
        set((state) => ({ settings: { ...state.settings, fontScale } })),
      setAutoNext: (autoNext) =>
        set((state) => ({ settings: { ...state.settings, autoNext } })),

      setShowSampleBanks: (showSampleBanks) =>
        set((state) => ({ settings: { ...state.settings, showSampleBanks } })),

      toggleFavorite: (questionId) =>
        set((state) => ({
          favorites: state.favorites.includes(questionId)
            ? state.favorites.filter((id) => id !== questionId)
            : [...state.favorites, questionId],
        })),
      clearFavorites: () => set({ favorites: [] }),

      recordWrong: (entry) =>
        set((state) => {
          const existing = state.wrongBook[entry.questionId]
          return {
            wrongBook: {
              ...state.wrongBook,
              [entry.questionId]: {
                ...entry,
                wrongCount: (existing?.wrongCount ?? 0) + 1,
                lastWrongAt: Date.now(),
              },
            },
          }
        }),
      removeWrong: (questionId) =>
        set((state) => {
          const next = { ...state.wrongBook }
          delete next[questionId]
          return { wrongBook: next }
        }),
      clearWrongBook: () => set({ wrongBook: {} }),

      addHistory: (entry) =>
        set((state) => {
          const daily = { ...state.daily }
          const current = daily[entry.dateKey] ?? {
            date: entry.dateKey,
            answered: 0,
            correct: 0,
          }
          daily[entry.dateKey] = {
            ...current,
            answered: current.answered + entry.answered,
            correct: current.correct + entry.correct,
          }
          return {
            history: [entry, ...state.history].slice(0, 100),
            daily,
          }
        }),
      clearHistory: () => set({ history: [], daily: {} }),

      setLastCollection: (collectionId) => set({ lastCollectionId: collectionId }),

      addBank: (bank) =>
        set((state) => ({
          banks: [
            ...state.banks.filter((item) => item.id !== bank.id),
            bank,
          ],
          banksVersion: state.banksVersion + 1,
        })),

      removeBank: (bankId) =>
        set((state) => ({
          banks: state.banks.filter((item) => item.id !== bankId),
          banksVersion: state.banksVersion + 1,
        })),

      addPaper: (paper) =>
        set((state) => ({
          papers: [paper, ...state.papers.filter((item) => item.id !== paper.id)].slice(0, 20),
        })),

      removePaper: (paperId) =>
        set((state) => ({ papers: state.papers.filter((item) => item.id !== paperId) })),

      resetProgress: () =>
        set({
          favorites: [],
          wrongBook: {},
          history: [],
          daily: {},
          lastCollectionId: null,
        }),

      restoreBackup: (data) =>
        set((state) => ({
          // 设置合并而非覆盖，保留用户当前的主题等偏好之外，
          // 备份中的设置优先（用户显式恢复的意图）。
          settings: { ...state.settings, ...data.settings },
          favorites: data.favorites,
          wrongBook: data.wrongBook,
          history: data.history,
          daily: data.daily,
          banks: data.banks,
          // banksVersion 递增以触发题库视图缓存失效。
          banksVersion: state.banksVersion + 1,
          papers: data.papers,
          lastCollectionId: null,
        })),
    }),
    {
      name: 'tiyu-store-v1',
      version: 3,
      storage: createJSONStorage(() => resilientStorage),
      migrate: (persisted, version) => {
        const fallback = {
          settings: initialSettings,
          favorites: [] as string[],
          wrongBook: {} as AppState['wrongBook'],
          history: [] as HistoryEntry[],
          daily: {} as AppState['daily'],
          lastCollectionId: null as string | null,
          banks: [] as ImportedBank[],
          banksVersion: 0,
          papers: [] as PaperRecord[],
        }
        if (version < 1 || typeof persisted !== 'object' || persisted === null) {
          return fallback
        }
        const data = persisted as Partial<AppState> & { settings?: Partial<AppSettings> }
        return {
          ...fallback,
          settings: { ...initialSettings, ...(data.settings ?? {}) },
          favorites: data.favorites ?? fallback.favorites,
          wrongBook: data.wrongBook ?? fallback.wrongBook,
          history: data.history ?? fallback.history,
          daily: data.daily ?? fallback.daily,
          lastCollectionId: data.lastCollectionId ?? null,
          banks: data.banks ?? fallback.banks,
          banksVersion: data.banksVersion ?? 0,
          papers: data.papers ?? fallback.papers,
        }
      },
      partialize: (state) => ({
        settings: state.settings,
        favorites: state.favorites,
        wrongBook: state.wrongBook,
        history: state.history,
        daily: state.daily,
        lastCollectionId: state.lastCollectionId,
        banks: state.banks,
        banksVersion: state.banksVersion,
        papers: state.papers,
      }),
    },
  ),
)
