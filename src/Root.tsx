import { useEffect, useState } from 'react'
import { App } from './App'
import { useServiceWorker } from './hooks/useServiceWorker'
import { useAppStore } from './store/useAppStore'

/**
 * 启动闸门。
 *
 * 数据现在来自设备内数据库，首帧在加载完成后渲染，
 * 否则会出现「先显示空题库、随后跳变」的闪烁与错误的空态判定。
 * 加载失败时给出明确出口而不是白屏：用户可以重试，旧数据仍在本机。
 */
export function Root() {
  useServiceWorker()
  const hydrate = useAppStore((state) => state.hydrate)
  const hydration = useAppStore((state) => state.hydration)
  const hydrationError = useAppStore((state) => state.hydrationError)
  const [attempt, setAttempt] = useState(0)

  useEffect(() => {
    void hydrate()
  }, [hydrate, attempt])

  if (hydration === 'ready') return <App />

  return (
    <div className="boot-screen" role="status" aria-live="polite">
      {hydration === 'error' ? (
        <>
          <h1 className="serif">无法打开本地数据库</h1>
          <p>{hydrationError}</p>
          <p>你的数据仍保留在本机，可以重试；若持续失败，请用备份文件恢复。</p>
          <button className="button" onClick={() => setAttempt((value) => value + 1)}>
            重试
          </button>
        </>
      ) : (
        <>
          <h1 className="serif">题匣</h1>
          <p>正在加载本地题库…</p>
        </>
      )}
    </div>
  )
}
