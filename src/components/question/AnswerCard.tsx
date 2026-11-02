import { useState } from 'react'
import type { Question } from '../../data/types'
import { isCorrect } from '../../lib/quiz'
import { ChevronDown } from '../ui/icons'

export interface AnswerCardProps {
  questions: Question[]
  answers: Record<string, number[]>
  checked?: Record<string, boolean>
  currentIndex: number
  onJump: (index: number) => void
}

/**
 * 答题卡。默认收起，展开后按题号跳转。
 * 移动端点击后自动收起，避免遮挡题目（由调用方 CSS 断点配合）。
 */
export function AnswerCard({ questions, answers, checked, currentIndex, onJump }: AnswerCardProps) {
  const [open, setOpen] = useState(false)

  return (
    <div className="aside-block outline-block">
      <button
        className="aside-title-button"
        onClick={() => setOpen((value) => !value)}
        aria-expanded={open}
      >
        <span className="aside-title">答题卡</span>
        <ChevronDown className={open ? ' flip' : ''} />
      </button>
      {open ? (
        <div className="outline-grid">
          {questions.map((question, questionIndex) => {
            const picked = (answers[question.id] ?? []).length > 0
            const done = Boolean(checked?.[question.id])
            const stateClass = done
              ? isCorrect(question, answers[question.id] ?? [])
                ? ' right'
                : ' wrong'
              : ''
            return (
              <button
                key={question.id}
                className={`outline-cell${picked ? ' picked' : ''}${stateClass}${
                  questionIndex === currentIndex ? ' current' : ''
                }`}
                onClick={() => {
                  onJump(questionIndex)
                  if (window.matchMedia('(max-width: 560px)').matches) setOpen(false)
                }}
                aria-label={`第 ${questionIndex + 1} 题${picked ? '，已作答' : '，未作答'}`}
                aria-current={questionIndex === currentIndex ? 'true' : undefined}
              >
                {questionIndex + 1}
              </button>
            )
          })}
        </div>
      ) : null}
    </div>
  )
}
