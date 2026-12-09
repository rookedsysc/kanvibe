'use client'

import { useState } from 'react'

const COPIED_LABEL_DURATION_MS = 1600

/** 셸 프롬프트 모양의 한 줄 명령과 복사 버튼이다. */
export default function CopyCommand({ command, copyLabel, copyText, copiedText }) {
  const [isCopied, setIsCopied] = useState(false)

  async function copyCommand() {
    await navigator.clipboard.writeText(command)
    setIsCopied(true)
    setTimeout(() => setIsCopied(false), COPIED_LABEL_DURATION_MS)
  }

  return (
    <div className="kv-prompt">
      <code><span className="kv-prompt-sign" aria-hidden="true">$</span>{command}</code>
      <button type="button" onClick={copyCommand} aria-label={copyLabel}>
        {isCopied ? copiedText : copyText}
      </button>
    </div>
  )
}
