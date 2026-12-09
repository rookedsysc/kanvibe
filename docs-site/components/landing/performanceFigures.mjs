/**
 * 홈의 Electron → Rust 비교 수치. Electron 앱이 남아 있던 마지막 커밋(7caaf4cb)에서
 * 두 앱을 같은 머신·같은 데이터로 번갈아 10회씩 실행한 중앙값이다(2026-12-09 측정).
 * 전체 표와 측정 환경은 content/<locale>/performance.mdx에 있다.
 */

const FIGURES = [
  {
    id: 'terminal-key',
    beforeValue: 33.1,
    afterValue: 19.8,
    unit: 'ms',
    label: {
      ko: '터미널 키 입력 → 화면 에코',
      en: 'Terminal key press → echo on screen',
      zh: '终端按键 → 屏幕回显'
    },
    headline: { ko: '1.7배 빠름', en: '1.7× faster', zh: '快 1.7 倍' }
  },
  {
    id: 'memory',
    beforeValue: 339.1,
    afterValue: 222.5,
    unit: 'MiB',
    label: {
      ko: '실행 중 메모리 (프로세스 전체 PSS)',
      en: 'Memory while running (PSS, all processes)',
      zh: '运行时内存（全部进程 PSS）'
    },
    headline: { ko: '34% 적음', en: '34% less', zh: '少 34%' }
  },
  {
    id: 'idle-cpu',
    beforeValue: 1.091,
    afterValue: 0.225,
    unit: '%',
    label: {
      ko: '60초 유휴 CPU (코어 1개 기준)',
      en: 'Idle CPU over 60 s (one core)',
      zh: '空闲 60 秒的 CPU（单核）'
    },
    headline: { ko: '4.8배 적음', en: '4.8× less', zh: '少 4.8 倍' }
  }
]

const SLOWER_NOTE = {
  ko: '느려진 항목도 있습니다. 앱을 켜서 첫 보드가 그려지기까지 751ms → 931ms, 보드에서 키를 눌러 화면이 바뀌기까지 15.9ms → 19.8ms로 Electron이 더 빨랐습니다. GPU 없는 Linux VM에서 잰 값입니다.',
  en: 'Some things got slower. From launch to the first board paint went from 751 ms to 931 ms, and a key press on the board to the next paint from 15.9 ms to 19.8 ms; Electron was faster there. Measured on a Linux VM without a GPU.',
  zh: '也有变慢的项目。从启动到首次绘制看板由 751ms 变为 931ms，在看板按键到画面更新由 15.9ms 变为 19.8ms，这两项 Electron 更快。数据测于无 GPU 的 Linux 虚拟机。'
}

function pickLocale(localizedText, locale) {
  return localizedText[locale] ?? localizedText.ko
}

/** 백분율은 숫자에 붙이고, 그 밖의 단위는 한 칸 띄운다. */
function formatMeasurement(value, unit) {
  return unit === '%' ? `${value}%` : `${value} ${unit}`
}

export function getPerformanceFigures(locale) {
  return FIGURES.map((figure) => ({
    id: figure.id,
    label: pickLocale(figure.label, locale),
    headline: pickLocale(figure.headline, locale),
    before: formatMeasurement(figure.beforeValue, figure.unit),
    after: formatMeasurement(figure.afterValue, figure.unit),
    afterRatioPercent: Math.round((figure.afterValue / figure.beforeValue) * 100)
  }))
}

export function getPerformanceSlowerNote(locale) {
  return pickLocale(SLOWER_NOTE, locale)
}
