import CopyCommand from './copy-command'
import { CompareGaps, CompareTable, InlineText } from './compare-table'
import { getLandingCopy } from './landingCopy.mjs'
import { getPerformanceFigures, getPerformanceSlowerNote } from './performanceFigures.mjs'
import { HOMEBREW_INSTALL_COMMAND, KANVIBE_LINKS } from '../../lib/kanvibeLinks.mjs'

const HERO_CHIPS = ['tmux', 'zellij', 'herdr', 'ssh', 'claude code', 'codex', 'gemini cli', 'opencode']
const TERMINAL_SESSION_SHOTS = ['session-tmux', 'session-zellij', 'session-herdr']

function ShotWindow({ title, isCentered = false, children }) {
  return (
    <div className={isCentered ? 'kv-window kv-window-centered' : 'kv-window'}>
      <div className="kv-window-bar" aria-hidden="true">
        <i /><i /><i /><span>{title}</span>
      </div>
      <div className="kv-window-shot">{children}</div>
    </div>
  )
}

function Screenshot({ name, alt, width = 1600, height = 1000, isEager = false }) {
  return (
    <img
      src={`/screenshots/${name}.png`}
      alt={alt}
      width={width}
      height={height}
      loading={isEager ? 'eager' : 'lazy'}
      fetchPriority={isEager ? 'high' : undefined}
    />
  )
}

function LoopVideo({ name, label, width = 1280, height = 800 }) {
  return (
    <video autoPlay muted loop playsInline preload="metadata" poster={`/videos/${name}.jpg`} width={width} height={height} aria-label={label}>
      <source src={`/videos/${name}.mp4`} type="video/mp4" />
    </video>
  )
}

function SectionHeading({ eyebrow, title, lead }) {
  return (
    <>
      <p className="kv-eyebrow">{eyebrow}</p>
      <h2>{title}</h2>
      {lead && <p className="kv-lead">{lead}</p>}
    </>
  )
}

function FactRows({ rows }) {
  return (
    <ul className="kv-rows">
      {rows.map(([label, text]) => (
        <li key={label}><b>{label}</b><span><InlineText text={text} /></span></li>
      ))}
    </ul>
  )
}

function HeroSection({ lang, copy }) {
  return (
    <section className="kv-hero">
      <div className="kv-wrap kv-hero-grid">
        <div>
          <p className="kv-eyebrow">{copy.eyebrow}</p>
          <h1>{copy.titleLead} <em>{copy.titleEmphasis}</em></h1>
          <p className="kv-lead">{copy.lead}</p>
          <CopyCommand command={HOMEBREW_INSTALL_COMMAND} copyLabel={copy.copyLabel} copyText={copy.copy} copiedText={copy.copied} />
          <div className="kv-actions">
            <a className="kv-button kv-button-primary" href={`/${lang}/installation`}>{copy.install}</a>
            <a className="kv-button" href={`/${lang}/quick-start`}>{copy.docs}</a>
          </div>
          <ul className="kv-chip-row">
            {HERO_CHIPS.map((chip) => <li key={chip} className="kv-chip">{chip}</li>)}
          </ul>
          <p className="kv-fact">{copy.fact}</p>
        </div>
        <ShotWindow title={copy.shotTitle}>
          <Screenshot name="board" alt={copy.shotAlt} isEager />
        </ShotWindow>
      </div>
    </section>
  )
}

function SplitSection({ id, copy, isReversed = false, children }) {
  return (
    <section className="kv-section" id={id}>
      <div className={`kv-wrap kv-split${isReversed ? ' kv-split-reversed' : ''}`}>
        <div className="kv-split-text">
          <SectionHeading eyebrow={copy.eyebrow} title={copy.title} lead={copy.lead} />
          <FactRows rows={copy.rows} />
        </div>
        {children}
      </div>
    </section>
  )
}

function TerminalSection({ copy }) {
  return (
    <section className="kv-section" id="terminal">
      <div className="kv-wrap">
        <SectionHeading eyebrow={copy.eyebrow} title={copy.title} lead={copy.lead} />
        <div className="kv-session-grid">
          {copy.cards.map((card, index) => (
            <article key={card.name} className="kv-session-card">
              <ShotWindow title={card.name}>
                <Screenshot name={TERMINAL_SESSION_SHOTS[index]} alt={card.shotAlt} />
              </ShotWindow>
              <h3>{card.name}</h3>
              <p><InlineText text={card.text} /></p>
            </article>
          ))}
        </div>
        <ShotWindow title="tmux new-window → KanVibe" isCentered>
          <LoopVideo name="tmux-window-sync" label={copy.syncLabel} />
        </ShotWindow>
        <FactRows rows={copy.rows} />
      </div>
    </section>
  )
}

function KeyboardSection({ copy }) {
  return (
    <section className="kv-section" id="keyboard">
      <div className="kv-wrap">
        <SectionHeading eyebrow={copy.eyebrow} title={copy.title} lead={copy.lead} />
        <div className="kv-split kv-split-wide">
          <ShotWindow title={copy.shotTitle}>
            <Screenshot name="command-palette" alt={copy.shotAlt} />
          </ShotWindow>
          <div className="kv-key-list">
            {copy.keys.map((entry) => (
              <div key={entry.title}>
                <p className="kv-keys">{entry.keys.map((key) => <kbd key={key}>{key}</kbd>)}</p>
                <h3>{entry.title}</h3>
                <p>{entry.text}</p>
              </div>
            ))}
            <p className="kv-fine">{copy.modNote}</p>
          </div>
        </div>
      </div>
    </section>
  )
}

function MobileSection({ lang, copy }) {
  return (
    <section className="kv-section" id="mobile">
      <div className="kv-wrap">
        <div className="kv-split kv-split-top">
          <div>
            <SectionHeading eyebrow={copy.eyebrow} title={copy.title} />
            <p className="kv-badge" role="status"><i aria-hidden="true" />{copy.badge}</p>
          </div>
          <div>
            <p className="kv-lead">{copy.lead}</p>
            <ol className="kv-steps">
              {copy.steps.map(([text]) => <li key={text}><InlineText text={text} /></li>)}
            </ol>
            <a className="kv-link" href={`/${lang}/mobile`}>{copy.guide} →</a>
          </div>
        </div>
        <div className="kv-phones">
          {copy.shots.map(([name, alt]) => (
            <div key={name} className="kv-phone">
              <Screenshot name={name} alt={alt} width={1080} height={2400} />
            </div>
          ))}
        </div>
      </div>
    </section>
  )
}

function PerformanceSection({ lang, copy }) {
  const figures = getPerformanceFigures(lang)

  return (
    <section className="kv-section" id="performance">
      <div className="kv-wrap">
        <SectionHeading eyebrow={copy.eyebrow} title={copy.title} lead={copy.lead} />
        <div className="kv-perf-grid">
          {figures.map((figure) => (
            <div key={figure.id}>
              <p className="kv-perf-label">{figure.label}</p>
              <p className="kv-perf-headline">{figure.headline}</p>
              <p className="kv-perf-pair">
                <span>{copy.before} {figure.before}</span>
                <span>{copy.after} {figure.after}</span>
              </p>
              <div className="kv-perf-bar" aria-hidden="true"><i style={{ width: `${figure.afterRatioPercent}%` }} /></div>
            </div>
          ))}
        </div>
        <p className="kv-fine">{getPerformanceSlowerNote(lang)}</p>
        <a className="kv-link" href={`/${lang}/performance`}>{copy.more} →</a>
      </div>
    </section>
  )
}

function CompareSection({ lang, copy }) {
  return (
    <section className="kv-section" id="compare">
      <div className="kv-wrap">
        <SectionHeading eyebrow={copy.eyebrow} title={copy.title} lead={copy.lead} />
        <CompareTable lang={lang} tableLabel={copy.tableLabel} />
        <CompareGaps lang={lang} title={copy.gapsTitle} />
        <a className="kv-link" href={`/${lang}/compare`}>{copy.more} →</a>
      </div>
    </section>
  )
}

function OpenSourceSection({ copy }) {
  return (
    <section className="kv-section" id="open-source">
      <div className="kv-wrap">
        <SectionHeading eyebrow={copy.eyebrow} title={copy.title} lead={copy.lead} />
        <div className="kv-contribute">
          <div>
            <ol className="kv-steps">
              {copy.steps.map(([text]) => <li key={text}><InlineText text={text} /></li>)}
            </ol>
            <div className="kv-actions">
              <a className="kv-button kv-button-primary" href={KANVIBE_LINKS.contributingGuide}>{copy.guide}</a>
              <a className="kv-button" href={KANVIBE_LINKS.issues}>{copy.issues}</a>
            </div>
          </div>
          <div className="kv-coffee">
            <h3>{copy.coffeeTitle}</h3>
            <p>{copy.coffeeText}</p>
            <a className="kv-button kv-button-coffee" href={KANVIBE_LINKS.buyMeACoffee}>{copy.coffee}</a>
          </div>
        </div>
      </div>
    </section>
  )
}

/** 문서 사이트 홈. 제품 소개와 설치·문서·기여로 가는 입구를 한 페이지에 둔다. */
export function Landing({ lang }) {
  const copy = getLandingCopy(lang)

  return (
    <main className="kv-landing">
      <HeroSection lang={lang} copy={copy.hero} />
      <SplitSection id="board" copy={copy.board}>
        <ShotWindow title={copy.board.shotTitle}>
          <Screenshot name="live-sessions-board" alt={copy.board.shotAlt} />
        </ShotWindow>
      </SplitSection>
      <SplitSection id="task-list" copy={copy.workspace} isReversed>
        <ShotWindow title={copy.workspace.shotTitle}>
          <LoopVideo name="worktree-view-arrow-keys" label={copy.workspace.shotAlt} />
        </ShotWindow>
      </SplitSection>
      <SplitSection id="notifications" copy={copy.notifications}>
        <ShotWindow title={copy.notifications.shotTitle}>
          <LoopVideo name="notification-open" label={copy.notifications.videoLabel} />
        </ShotWindow>
      </SplitSection>
      <TerminalSection copy={copy.terminal} />
      <SplitSection id="pane-chat" copy={copy.chat}>
        <ShotWindow title={copy.chat.shotTitle}>
          <LoopVideo name="pane-chat-send" label={copy.chat.videoLabel} />
        </ShotWindow>
      </SplitSection>
      <KeyboardSection copy={copy.keyboard} />
      <MobileSection lang={lang} copy={copy.mobile} />
      <PerformanceSection lang={lang} copy={copy.performance} />
      <CompareSection lang={lang} copy={copy.compare} />
      <OpenSourceSection copy={copy.openSource} />
    </main>
  )
}
