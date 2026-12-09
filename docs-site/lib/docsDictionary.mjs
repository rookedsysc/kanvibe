/**
 * 문서 사이트 껍데기(상단바, 사이드바, 푸터)에 쓰는 로케일별 문구다.
 * 레이아웃과 구조화 데이터가 같은 문구를 써야 해서 한곳에 모아 둔다.
 */

const dictionaries = {
  ko: {
    structuredDataDescription: 'tmux, zellij, Herdr 세션 위에서 AI 코딩 에이전트 작업을 칸반으로 관리하는 macOS 네이티브 앱입니다. 작업마다 브랜치, git worktree, 터미널 세션을 묶고, iOS·Android 앱으로 휴대폰에서도 같은 터미널을 이어 씁니다.',
    skipToContent: '본문으로 건너뛰기',
    topNavLabel: '주요 메뉴',
    topNav: [
      ['/installation', '문서'],
      ['/features', '기능'],
      ['/compare', '비교'],
      ['/performance', '성능'],
      ['/contributing', '기여하기']
    ],
    install: '설치',
    sidebarLabel: '문서 메뉴',
    nav: [
      ['/', '홈'],
      ['/installation', '설치'],
      ['/quick-start', 'Quick Start'],
      ['/features', '기능'],
      ['/compare', '다른 도구와 비교'],
      ['/performance', '성능 벤치마크'],
      ['/mobile', '모바일'],
      ['/settings', '설정'],
      ['/shortcuts', '단축키'],
      ['/contributing', '기여하기']
    ],
    repo: 'GitHub 저장소',
    footer: {
      contributing: '기여하기',
      issues: '이슈',
      note: 'AGPL-3.0 오픈소스 · 화면은 시험용 데이터로 찍었습니다'
    },
    notFound: {
      title: '페이지를 찾을 수 없습니다',
      description: '주소가 바뀌었거나 없는 페이지입니다. 메뉴에서 다른 문서를 고르거나 문서 홈으로 이동하세요.',
      homeLink: '문서 홈으로'
    }
  },
  en: {
    structuredDataDescription: 'Native macOS app that runs a Kanban board for AI coding agent work on top of your tmux, zellij, or Herdr sessions. Each task gets its own branch, git worktree, and terminal session, and the iOS/Android app opens the same terminal on your phone.',
    skipToContent: 'Skip to content',
    topNavLabel: 'Main menu',
    topNav: [
      ['/installation', 'Docs'],
      ['/features', 'Features'],
      ['/compare', 'Compare'],
      ['/performance', 'Performance'],
      ['/contributing', 'Contribute']
    ],
    install: 'Install',
    sidebarLabel: 'Documentation menu',
    nav: [
      ['/', 'Home'],
      ['/installation', 'Installation'],
      ['/quick-start', 'Quick Start'],
      ['/features', 'Features'],
      ['/compare', 'Compared with other tools'],
      ['/performance', 'Performance benchmark'],
      ['/mobile', 'Mobile'],
      ['/settings', 'Settings'],
      ['/shortcuts', 'Shortcuts'],
      ['/contributing', 'Contributing']
    ],
    repo: 'GitHub repository',
    footer: {
      contributing: 'Contributing',
      issues: 'Issues',
      note: 'AGPL-3.0 open source · Screens use test data'
    },
    notFound: {
      title: 'Page not found',
      description: 'This page moved or does not exist. Pick another guide from the menu or go to the docs home.',
      homeLink: 'Go to docs home'
    }
  },
  zh: {
    structuredDataDescription: '在 tmux、zellij、Herdr 会话之上用看板管理 AI 编程代理任务的 macOS 原生应用。每个任务对应自己的分支、git worktree 和终端会话，iOS/Android 应用可在手机上打开同一个终端。',
    skipToContent: '跳到正文',
    topNavLabel: '主菜单',
    topNav: [
      ['/installation', '文档'],
      ['/features', '功能'],
      ['/compare', '对比'],
      ['/performance', '性能'],
      ['/contributing', '参与贡献']
    ],
    install: '安装',
    sidebarLabel: '文档菜单',
    nav: [
      ['/', '首页'],
      ['/installation', '安装'],
      ['/quick-start', 'Quick Start'],
      ['/features', '功能'],
      ['/compare', '与其他工具对比'],
      ['/performance', '性能基准测试'],
      ['/mobile', '移动端'],
      ['/settings', '设置'],
      ['/shortcuts', '快捷键'],
      ['/contributing', '参与贡献']
    ],
    repo: 'GitHub 仓库',
    footer: {
      contributing: '参与贡献',
      issues: 'Issues',
      note: 'AGPL-3.0 开源 · 截图使用测试数据'
    },
    notFound: {
      title: '找不到页面',
      description: '该页面已移动或不存在。请从菜单中选择其他文档，或返回文档首页。',
      homeLink: '返回文档首页'
    }
  }
}

export function getDocsDictionary(locale) {
  return dictionaries[locale] ?? dictionaries.ko
}
