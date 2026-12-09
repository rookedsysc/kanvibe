import { getCompareTable } from './compareTable.mjs'

/** 문구 안의 `코드`를 <code>로 바꾼다. 문구 파일은 마크다운 없이 백틱만 쓴다. */
export function InlineText({ text }) {
  const parts = text.split('`')
  return parts.map((part, index) => (index % 2 === 1 ? <code key={index}>{part}</code> : part))
}

/** 홈은 요약 행만, 비교 페이지는 모든 행을 보인다. KanVibe 열은 브랜드 색 배경으로 구분한다. */
export function CompareTable({ lang, tableLabel, isSummaryOnly = true }) {
  const table = getCompareTable(lang, { isSummaryOnly })

  return (
    <>
      <div className="kv-table-scroll" tabIndex={0} role="region" aria-label={tableLabel}>
        <table className="kv-compare">
          <thead>
            <tr>{table.columns.map((column, index) => <th key={column} className={index === 1 ? 'kv-own' : undefined}>{column}</th>)}</tr>
          </thead>
          <tbody>
            {table.rows.map(([label, ...cells]) => (
              <tr key={label}>
                <th scope="row">{label}</th>
                {cells.map((cell, index) => <td key={index} className={index === 0 ? 'kv-own' : undefined}><InlineText text={cell} /></td>)}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="kv-fine">{table.sourceNote}</p>
    </>
  )
}

/** KanVibe가 아직 못 하는 일 목록. */
export function CompareGaps({ lang, title }) {
  const { gaps } = getCompareTable(lang)

  return (
    <div className="kv-gaps">
      <h3>{title}</h3>
      <ul>{gaps.map((gap) => <li key={gap}><InlineText text={gap} /></li>)}</ul>
    </div>
  )
}
