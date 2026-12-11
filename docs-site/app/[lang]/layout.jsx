import LanguageSwitcher from './language-switcher'
import { getDocsDictionary } from '../../lib/docsDictionary.mjs'
import { KANVIBE_LINKS } from '../../lib/kanvibeLinks.mjs'
import { resolvePinnedSiteUrl } from '../../lib/docsSite.mjs'
import './styles.css'

const pinnedSiteUrl = resolvePinnedSiteUrl()

export const metadata = {
  ...(pinnedSiteUrl ? { metadataBase: new URL(pinnedSiteUrl) } : {}),
  title: {
    default: 'KanVibe',
    template: '%s · KanVibe'
  },
  description: 'Terminal-first Kanban for AI coding agents: tasks, branches, git worktrees, and tmux, zellij, or Herdr sessions on one board, with a mobile companion.',
  applicationName: 'KanVibe',
  generator: 'Nextra',
  icons: {
    icon: [
      { url: '/favicon.ico' },
      { url: '/icon.png', type: 'image/png', sizes: '512x512' }
    ],
    apple: [{ url: '/apple-icon.png', type: 'image/png', sizes: '180x180' }]
  },
  openGraph: {
    title: 'KanVibe',
    description: 'Terminal-first Kanban for AI coding agents, with git worktrees and tmux, zellij, or Herdr sessions per task.',
    siteName: 'KanVibe',
    type: 'website',
    ...(pinnedSiteUrl ? {
      images: [{ url: '/branding/og-image.png', width: 1200, height: 630, alt: 'KanVibe' }]
    } : {})
  },
  ...(pinnedSiteUrl ? {
    twitter: {
      card: 'summary_large_image',
      images: ['/branding/og-image.png']
    }
  } : {})
}

function KanVibeLogo({ lang }) {
  return (
    <a className="kv-logo" href={`/${lang}`} aria-label="KanVibe">
      <img className="kv-logo-image" src="/icon.png" alt="" width="24" height="24" />
      <span>KanVibe</span>
    </a>
  )
}

export default async function RootLayout({ children, params }) {
  const { lang } = await params
  const dictionary = getDocsDictionary(lang)

  return (
    <html lang={lang} dir="ltr" suppressHydrationWarning>
      <body>
        <a className="kv-skip" href="#main">{dictionary.skipToContent}</a>
        <header className="kv-topbar">
          <div className="kv-topbar-inner">
            <KanVibeLogo lang={lang} />
            <nav className="kv-topnav" aria-label={dictionary.topNavLabel}>
              {dictionary.topNav.map(([href, label]) => (
                <a key={href} href={`/${lang}${href}`}>{label}</a>
              ))}
            </nav>
            <div className="kv-topbar-actions">
              <LanguageSwitcher currentLang={lang} />
              <a className="kv-button kv-button-ghost" href={KANVIBE_LINKS.repository}>GitHub</a>
              <a className="kv-button kv-button-primary" href={`/${lang}/installation`}>{dictionary.install}</a>
            </div>
          </div>
        </header>
        <div id="main">
          {children}
        </div>
        <footer className="kv-footer">
          <div className="kv-footer-inner">
            <span className="kv-footer-brand">KanVibe</span>
            <a href={KANVIBE_LINKS.repository}>GitHub</a>
            <a href={`/${lang}/contributing`}>{dictionary.footer.contributing}</a>
            <a href={KANVIBE_LINKS.issues}>{dictionary.footer.issues}</a>
            <a href={KANVIBE_LINKS.buyMeACoffee}>Buy Me a Coffee</a>
            <span className="kv-footer-note">{dictionary.footer.note}</span>
          </div>
        </footer>
      </body>
    </html>
  )
}
