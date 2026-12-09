// 문서 사이트 홈 화면의 문구로 저장소 README 세 개(en·ko·zh)를 만든다.
// 홈 문구(landingCopy·performanceFigures·compareTable)를 그대로 읽으므로, README를 손으로 고치지 말고 홈 문구를 고친 뒤 이 스크립트를 다시 실행한다.
// 사용: node docs-site/scripts/generate-readme.mjs
import { writeFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

import { getLandingCopy } from '../components/landing/landingCopy.mjs'
import { getPerformanceFigures, getPerformanceSlowerNote } from '../components/landing/performanceFigures.mjs'
import { getCompareTable } from '../components/landing/compareTable.mjs'

const REPOSITORY_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..')
const REPOSITORY_URL = 'https://github.com/rookedsysc/kanvibe'
// 통계 차트는 main의 track-stats 워크플로가 매일 다시 그린다. 어느 브랜치에서 README를 보더라도 최신 차트가 보이도록 main의 파일을 가리킨다.
const STATS_CHART_URL = 'https://raw.githubusercontent.com/rookedsysc/kanvibe/main/docs/images/readme'

/** 언어마다 README가 놓이는 자리와, 그 자리에서 본 상대 경로 */
const README_TARGETS = [
  { locale: 'en', file: 'README.md', prefix: '.', contributing: './CONTRIBUTING.md', languageLinks: '[KO](./docs/README.ko.md) | [ZH](./docs/README.zh.md)' },
  { locale: 'ko', file: 'docs/README.ko.md', prefix: '..', contributing: './CONTRIBUTING.ko.md', languageLinks: '[EN](../README.md) | [ZH](./README.zh.md)' },
  { locale: 'zh', file: 'docs/README.zh.md', prefix: '..', contributing: './CONTRIBUTING.zh.md', languageLinks: '[EN](../README.md) | [KO](./README.ko.md)' }
]

/** 홈 화면에는 없고 README에만 필요한 문구 */
const README_LABELS = {
  en: {
    install: 'Install',
    docs: 'Docs',
    contribute: 'Contributing',
    linuxComment: 'Linux (Debian/Ubuntu): the .deb from Releases',
    otherLinux: `On other Linux distributions, extract the \`tar.gz\` from [Releases](${REPOSITORY_URL}/releases) and run \`bin/kanvibe\`.`,
    playVideo: 'Click the image to play the video',
    statsTitle: 'Project stats',
    downloadsAlt: 'KanVibe download trend (monthly)',
    downloadsText: 'Downloads, all-time monthly trend. Updated daily from GitHub Release asset download counts.',
    downloadsRecentAlt: 'KanVibe download trend (last 30 days)',
    starsAlt: 'KanVibe GitHub star trend (monthly)',
    starsText: 'GitHub stars, all-time monthly trend.',
    starsRecentAlt: 'KanVibe GitHub star trend (last 30 days)',
    recent: 'Last 30 days',
    license: 'License'
  },
  ko: {
    install: '설치',
    docs: '문서',
    contribute: '기여하기',
    linuxComment: 'Linux (Debian·Ubuntu): Releases에서 받은 .deb',
    otherLinux: `다른 Linux 배포판은 [Releases](${REPOSITORY_URL}/releases)의 \`tar.gz\`를 풀어 \`bin/kanvibe\`를 실행합니다.`,
    playVideo: '이미지를 누르면 영상이 재생됩니다',
    statsTitle: '프로젝트 통계',
    downloadsAlt: 'KanVibe 다운로드 추이 (월간)',
    downloadsText: '다운로드 수, 전체 기간 월별 추이입니다. GitHub Release 파일의 다운로드 수를 매일 모아 반영합니다.',
    downloadsRecentAlt: 'KanVibe 다운로드 추이 (최근 30일)',
    starsAlt: 'KanVibe GitHub 스타 추이 (월간)',
    starsText: 'GitHub 스타 수, 전체 기간 월별 추이입니다.',
    starsRecentAlt: 'KanVibe GitHub 스타 추이 (최근 30일)',
    recent: '최근 30일',
    license: '라이선스'
  },
  zh: {
    install: '安装',
    docs: '文档',
    contribute: '参与贡献',
    linuxComment: 'Linux (Debian·Ubuntu)：Releases 中的 .deb',
    otherLinux: `其他 Linux 发行版请解压 [Releases](${REPOSITORY_URL}/releases) 中的 \`tar.gz\` 并运行 \`bin/kanvibe\`。`,
    playVideo: '点击图片播放视频',
    statsTitle: '项目统计',
    downloadsAlt: 'KanVibe 下载趋势（按月）',
    downloadsText: '下载量，全部历史的按月趋势。每日统计 GitHub Release 文件的下载次数并更新。',
    downloadsRecentAlt: 'KanVibe 下载趋势（最近 30 天）',
    starsAlt: 'KanVibe GitHub star 数量趋势（按月）',
    starsText: 'GitHub star 数量，全部历史的按月趋势。',
    starsRecentAlt: 'KanVibe GitHub star 数量趋势（最近 30 天）',
    recent: '最近 30 天',
    license: '许可证'
  }
}

const TERMINAL_SESSION_SHOTS = ['session-tmux', 'session-zellij', 'session-herdr']

function buildReadme({ locale, prefix, contributing, languageLinks }) {
  const copy = getLandingCopy(locale)
  const labels = README_LABELS[locale]
  const media = `${prefix}/docs-site/public`
  const docsUrl = `https://kanvibe.rookedsysc.com/${locale}`

  const heading = (section) => `<sub>${section.eyebrow.toUpperCase()}</sub>\n\n## ${section.title}`
  const factTable = (rows) => ['| | |', '| --- | --- |', ...rows.map(([key, value]) => `| **${key}** | ${value} |`)].join('\n')
  const screenshot = (name, alt) => `<img src="${media}/screenshots/${name}.png" alt="${alt}" width="100%">`
  // GitHub README는 저장소의 mp4를 본문에서 재생하지 않으므로, 첫 프레임 이미지를 영상 파일에 링크한다.
  const video = (name, label) => `[![${label}](${media}/videos/${name}.jpg)](${media}/videos/${name}.mp4)\n\n<sub>${labels.playVideo}</sub>`
  const splitSection = (section, sectionMedia) => [heading(section), section.lead, sectionMedia, factTable(section.rows)].join('\n\n')
  const numberedSteps = (steps) => steps.map(([text], index) => `${index + 1}. ${text}`).join('\n')

  const sections = [
    buildHero(copy.hero, { labels, docsUrl, languageLinks, prefix, screenshot }),
    buildInstall(labels),
    // 홈에서는 히어로와 보드 섹션이 나란히 놓여 같은 보드 화면이 두 번 보여도 어색하지 않다.
    // README는 위아래로 이어져 같은 그림이 연달아 보이므로, 보드 섹션은 그림 없이 표만 둔다.
    [heading(copy.board), copy.board.lead, factTable(copy.board.rows)].join('\n\n'),
    splitSection(copy.workspace, video('worktree-view-arrow-keys', copy.workspace.shotAlt)),
    splitSection(copy.notifications, video('notification-open', copy.notifications.videoLabel)),
    buildTerminal(copy.terminal, { heading, screenshot, video, factTable }),
    splitSection(copy.chat, video('pane-chat-send', copy.chat.videoLabel)),
    buildKeyboard(copy.keyboard, { heading, screenshot }),
    buildMobile(copy.mobile, { heading, media, docsUrl, numberedSteps }),
    buildPerformance(copy.performance, locale, { heading, docsUrl }),
    buildCompare(copy.compare, locale, { heading, docsUrl }),
    buildOpenSource(copy.openSource, { heading, contributing, numberedSteps }),
    buildStats(labels),
    `## ${labels.license}\n\n[AGPL-3.0](${prefix}/LICENSE)`,
    `## Inspired By\n\n- [workmux](https://github.com/raine/workmux) — tmux workspace manager\n- [vibe-kanban](https://github.com/BloopAI/vibe-kanban) — AI-powered Kanban board`
  ]

  return `<!-- docs-site/scripts/generate-readme.mjs가 만든 파일입니다. 직접 고치지 말고 docs-site 홈 문구를 고친 뒤 다시 실행하세요. -->\n\n${sections.join('\n\n---\n\n')}\n`
}

function buildHero(hero, { labels, docsUrl, languageLinks, prefix, screenshot }) {
  return `<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="${prefix}/public/branding/kanvibe-logo-light.png">
  <img src="${prefix}/public/branding/kanvibe-logo.png" alt="KanVibe" width="320" height="87">
</picture>

<sub>${hero.eyebrow.toUpperCase()}</sub>

# ${hero.titleLead}<br>${hero.titleEmphasis}

${hero.lead}

[${labels.install}](#${labels.install.toLowerCase()}) · [${labels.docs}](${docsUrl}) · [${labels.contribute}](#open-source)

<sub>${hero.fact}</sub>

${languageLinks}

</div>

${screenshot('board', hero.shotAlt)}`
}

function buildInstall(labels) {
  return `## ${labels.install}

\`\`\`bash
# macOS
brew install --cask rookedsysc/kanvibe/kanvibe

# ${labels.linuxComment}
sudo apt install ./kanvibe_<version>_amd64.deb
\`\`\`

${labels.otherLinux}`
}

function buildTerminal(terminal, { heading, screenshot, video, factTable }) {
  const sessionCells = terminal.cards
    .map((card, index) => `<td width="33%" valign="top">${screenshot(TERMINAL_SESSION_SHOTS[index], card.shotAlt)}<h3>${card.name}</h3>\n\n${card.text}\n\n</td>`)
    .join('\n')

  return `${heading(terminal)}

${terminal.lead}

<table>
<tr>
${sessionCells}
</tr>
</table>

${video('tmux-window-sync', terminal.syncLabel)}

${factTable(terminal.rows)}`
}

function buildKeyboard(keyboard, { heading, screenshot }) {
  const keyRows = keyboard.keys.map((entry) => `| ${entry.keys.map((key) => `<kbd>${key}</kbd>`).join(' + ')} | **${entry.title}** ${entry.text} |`)

  return `${heading(keyboard)}

${keyboard.lead}

${screenshot('command-palette', keyboard.shotAlt)}

| | |
| --- | --- |
${keyRows.join('\n')}

<sub>${keyboard.modNote}</sub>`
}

function buildMobile(mobile, { heading, media, docsUrl, numberedSteps }) {
  const phoneCells = mobile.shots.map(([name, alt]) => `<td width="25%"><img src="${media}/screenshots/${name}.png" alt="${alt}"></td>`).join('\n')

  return `${heading(mobile)}

> ${mobile.badge}

${mobile.lead}

<table>
<tr>
${phoneCells}
</tr>
</table>

${numberedSteps(mobile.steps)}

[${mobile.guide}](${docsUrl}/mobile)`
}

function buildPerformance(performance, locale, { heading, docsUrl }) {
  const figureRows = getPerformanceFigures(locale).map((figure) => `| ${figure.label} | ${figure.before} | ${figure.after} | **${figure.headline}** |`)

  return `${heading(performance)}

${performance.lead}

| | ${performance.before} | ${performance.after} | |
| --- | --- | --- | --- |
${figureRows.join('\n')}

${getPerformanceSlowerNote(locale)}

[${performance.more}](${docsUrl}/performance)`
}

function buildCompare(compareCopy, locale, { heading, docsUrl }) {
  const compareTable = getCompareTable(locale, { isSummaryOnly: true })
  const tableRows = compareTable.rows.map((cells) => `| ${cells.join(' | ')} |`)

  return `${heading(compareCopy)}

${compareCopy.lead}

| ${compareTable.columns.join(' | ')} |
| ${compareTable.columns.map(() => '---').join(' | ')} |
${tableRows.join('\n')}

**${compareCopy.gapsTitle}**

${compareTable.gaps.map((gap) => `- ${gap}`).join('\n')}

[${compareCopy.more}](${docsUrl}/compare)`
}

function buildOpenSource(openSource, { heading, contributing, numberedSteps }) {
  return `<a id="open-source"></a>

${heading(openSource)}

${openSource.lead}

${numberedSteps(openSource.steps)}

[${openSource.guide}](${contributing}) · [${openSource.issues}](${REPOSITORY_URL}/issues)

**${openSource.coffeeTitle}**: ${openSource.coffeeText} [${openSource.coffee}](https://buymeacoffee.com/rookedsysc)`
}

function buildStats(labels) {
  const chart = (file, alt) => `<img src="${STATS_CHART_URL}/${file}" alt="${alt}" width="100%">`
  const recentChart = (file, alt) => `<details>\n<summary>${labels.recent}</summary>\n\n${chart(file, alt)}\n\n</details>`

  return `## ${labels.statsTitle}

${chart('downloads-chart-monthly.svg', labels.downloadsAlt)}

${labels.downloadsText}

${recentChart('downloads-chart.svg', labels.downloadsRecentAlt)}

${chart('star-history-chart-monthly.svg', labels.starsAlt)}

${labels.starsText}

${recentChart('star-history-chart.svg', labels.starsRecentAlt)}`
}

for (const target of README_TARGETS) {
  writeFileSync(path.join(REPOSITORY_ROOT, target.file), buildReadme(target))
  console.log(`wrote ${target.file}`)
}
