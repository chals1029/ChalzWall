import { motion, useReducedMotion } from 'motion/react';
import {
  ArrowUpRight,
  Download,
  Github,
  Keyboard,
  Layers,
  Lock,
  Monitor,
  ShieldCheck,
  SkipForward,
  type LucideIcon,
} from 'lucide-react';
import { SHORTCUT_GUARANTEES, SUITE_APPS, WINDOWS_RELEASE } from '../data/wallData';
import { EASE_OUT_STRONG, REDUCED_INSTANT } from '../lib/motionTokens';
import { SpotlightCard } from './MotionPrimitives';

const SHORTCUT_ICONS: Record<string, LucideIcon> = {
  'pause-hotkey': Keyboard,
  'next-hotkey': SkipForward,
  'tab-keys': Layers,
  'esc-trim': Monitor,
  'offline-core': Lock,
  'safe-win32': ShieldCheck,
};

function itemDelay(idx: number): number {
  const col = idx % 3;
  const row = Math.floor(idx / 3);
  return Math.min(0.22, row * 0.045 + col * 0.032);
}

export function DesktopSuite() {
  const reduceMotion = useReducedMotion() ?? false;

  return (
    <section
      id="suite"
      className="scroll-mt-16 border-t border-[var(--rim-hairline)] py-20 sm:py-24"
    >
      <div className="mx-auto max-w-6xl px-4 sm:px-6">
        <div className="mb-10 flex items-start gap-4">
          <img
            src="/brand/chalzwall-icon-display.png"
            alt="Chalz Desktop Suite emblem"
            width={48}
            height={48}
            className="mt-0.5 h-12 w-12 shrink-0 rounded-[13px] shadow-[var(--shadow-emblem)]"
          />
          <div>
            <p className="font-mono-tabular text-[11px] font-medium uppercase tracking-[0.14em] text-[var(--ink-muted)]">
              Chalz Desktop Suite
            </p>
            <h2 className="mt-1.5 text-2xl font-bold tracking-[-0.03em] text-[var(--ink-primary)] sm:text-4xl">
              Pure-Rust companions for Windows.
            </h2>
          </div>
        </div>

        {/* Companion App Card Grid: ChalzWall (Active) + ChalzDock */}
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          {SUITE_APPS.map((app, idx) => (
            <SpotlightCard
              key={app.id}
              spotSize={320}
              className={`rounded-[20px] border transition-[border-color,background-color] duration-150 ${
                app.isCurrent
                  ? 'border-[var(--rim-featured)] bg-[var(--bg-spec-featured)] shadow-[var(--shadow-glass-btn)]'
                  : 'border-[var(--rim-hairline)] bg-[var(--bg-surface)] hover:border-[var(--rim-hover)]'
              }`}
            >
              <motion.div
                initial={reduceMotion ? false : { opacity: 0, y: 12 }}
                whileInView={{ opacity: 1, y: 0 }}
                viewport={{ once: true, amount: 0.25 }}
                transition={
                  reduceMotion
                    ? REDUCED_INSTANT
                    : { duration: 0.4, delay: idx * 0.06, ease: EASE_OUT_STRONG }
                }
                className="flex h-full flex-col justify-between p-6 sm:p-7"
              >
                <div>
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-3">
                      {app.isCurrent ? (
                        <img
                          src="/brand/chalzwall-logo.png"
                          alt="ChalzWall"
                          width={38}
                          height={38}
                          className="h-[38px] w-[38px] rounded-[10px] object-cover shadow-[var(--shadow-logo-nav)]"
                        />
                      ) : (
                        <div className="flex h-[38px] w-[38px] items-center justify-center rounded-[10px] border border-[var(--rim-control)] bg-[var(--bg-surface-subtle)] text-[var(--ink-platinum)]">
                          <Layers className="h-4 w-4" aria-hidden="true" />
                        </div>
                      )}
                      <div>
                        <h3 className="text-lg font-bold tracking-[-0.02em] text-[var(--ink-primary)]">
                          {app.name}
                        </h3>
                        <p className="text-xs text-[var(--ink-muted)]">{app.tagline}</p>
                      </div>
                    </div>

                    {app.isCurrent ? (
                      <span className="font-mono-tabular inline-flex items-center gap-1.5 rounded-full border border-[var(--accent-emerald-border)] bg-[var(--accent-emerald-bg)] px-2.5 py-1 text-[10px] font-medium uppercase tracking-wider text-[var(--accent-emerald)]">
                        <span className="h-1.5 w-1.5 rounded-full bg-[var(--accent-emerald-dot)]" />
                        {app.statusLabel}
                      </span>
                    ) : (
                      <span className="font-mono-tabular rounded-full border border-[var(--rim-control)] bg-[var(--bg-pill)] px-2.5 py-1 text-[10px] font-medium uppercase tracking-wider text-[var(--ink-badge)]">
                        {app.statusLabel}
                      </span>
                    )}
                  </div>

                  <p className="font-mono-tabular mt-4 text-[11px] text-[var(--ink-subtle)]">
                    {app.version} · {app.stackNote}
                  </p>

                  <p className="mt-2.5 text-sm leading-relaxed text-[var(--ink-muted)]">
                    {app.summary}
                  </p>

                  <ul className="mt-4 space-y-2 border-t border-[var(--rim-hairline)] pt-4">
                    {app.highlights.map((line) => (
                      <li
                        key={line}
                        className="flex items-start gap-2.5 text-xs leading-relaxed text-[var(--ink-secondary)]"
                      >
                        <span
                          aria-hidden="true"
                          className="mt-[6px] h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--ink-platinum)] opacity-75"
                        />
                        <span>{line}</span>
                      </li>
                    ))}
                  </ul>
                </div>

                <div className="mt-6 flex flex-wrap items-center gap-2.5 border-t border-[var(--rim-hairline)] pt-5">
                  {app.isCurrent ? (
                    <a
                      href={app.primaryHref}
                      download={WINDOWS_RELEASE.fileName}
                      className="inline-flex items-center gap-1.5 rounded-full bg-[var(--cta-primary-bg)] px-4 py-2 text-xs font-semibold text-[var(--cta-primary-ink)] shadow-[var(--cta-nav-shadow)] transition-[background-color,transform] duration-150 ease-[cubic-bezier(0.23,1,0.32,1)] hover:bg-[var(--cta-primary-bg-hover)] motion-safe:active:scale-[0.97]"
                    >
                      <Download className="h-3.5 w-3.5 stroke-[2.25]" />
                      <span>{app.primaryLabel}</span>
                    </a>
                  ) : (
                    <a
                      href={app.primaryHref}
                      target="_blank"
                      rel="noopener noreferrer"
                      className="inline-flex items-center gap-1.5 rounded-full bg-[var(--cta-primary-bg)] px-4 py-2 text-xs font-semibold text-[var(--cta-primary-ink)] shadow-[var(--cta-nav-shadow)] transition-[background-color,transform] duration-150 ease-[cubic-bezier(0.23,1,0.32,1)] hover:bg-[var(--cta-primary-bg-hover)] motion-safe:active:scale-[0.97]"
                    >
                      <span>{app.primaryLabel}</span>
                      <ArrowUpRight className="h-3.5 w-3.5 stroke-[2.25]" />
                    </a>
                  )}

                  <a
                    href={app.secondaryHref}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="inline-flex items-center gap-1.5 rounded-full border border-[var(--rim-cta)] bg-[var(--bg-pill-subtle)] px-3.5 py-2 text-xs font-medium text-[var(--ink-platinum)] transition-[background-color,border-color,transform] duration-150 ease-[cubic-bezier(0.23,1,0.32,1)] hover:border-[var(--rim-hover)] hover:bg-[var(--bg-pill-hover)] motion-safe:active:scale-[0.97]"
                  >
                    <Github className="h-3.5 w-3.5" />
                    <span>{app.secondaryLabel}</span>
                  </a>
                </div>
              </motion.div>
            </SpotlightCard>
          ))}
        </div>

        {/* Hairline Shortcuts & Security Index */}
        <div className="mt-12 grid grid-cols-1 border-y border-[var(--rim-hairline)] sm:grid-cols-2 lg:grid-cols-3">
          {SHORTCUT_GUARANTEES.map((item, idx) => {
            const Icon = SHORTCUT_ICONS[item.id] ?? Monitor;
            const isLastMobile = idx === SHORTCUT_GUARANTEES.length - 1;
            const isBottomRowSm = idx >= SHORTCUT_GUARANTEES.length - 2;
            const isBottomRowLg = idx >= SHORTCUT_GUARANTEES.length - 3;
            const isLeftColSm = idx % 2 === 0;
            const isRightColLg = idx % 3 === 2;
            const cellBorders = `${
              isLastMobile ? 'border-b-0' : 'border-b border-[var(--rim-hairline)]'
            } ${isBottomRowSm ? 'sm:border-b-0' : 'sm:border-b sm:border-[var(--rim-hairline)]'} ${
              isBottomRowLg ? 'lg:border-b-0' : 'lg:border-b lg:border-[var(--rim-hairline)]'
            } ${isLeftColSm ? 'sm:border-r sm:border-[var(--rim-hairline)]' : ''} ${
              isRightColLg ? 'lg:border-r-0' : 'lg:border-r lg:border-[var(--rim-hairline)]'
            }`;

            return (
              <SpotlightCard key={item.id} spotSize={250} className={cellBorders}>
                <motion.div
                  initial={reduceMotion ? false : { opacity: 0, y: 10 }}
                  whileInView={{ opacity: 1, y: 0 }}
                  viewport={{ once: true, amount: 0.2 }}
                  transition={
                    reduceMotion
                      ? REDUCED_INSTANT
                      : {
                          duration: 0.38,
                          delay: itemDelay(idx),
                          ease: EASE_OUT_STRONG,
                        }
                  }
                  className="p-5 sm:p-6"
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="font-mono-tabular text-[10px] font-medium uppercase tracking-[0.12em] text-[var(--ink-subtle)]">
                      {item.category}
                    </span>
                    {item.shortcut && (
                      <kbd className="font-mono-tabular max-w-full break-words rounded border border-[var(--rim-control)] bg-[var(--bg-pill)] px-1.5 py-0.5 text-[10px] leading-snug text-[var(--ink-platinum)]">
                        {item.shortcut}
                      </kbd>
                    )}
                  </div>

                  <div className="mt-2.5 flex items-center gap-2.5">
                    <Icon className="h-4 w-4 shrink-0 text-[var(--ink-platinum)]" />
                    <h3 className="text-[14px] font-semibold tracking-[-0.01em] text-[var(--ink-primary)]">
                      {item.title}
                    </h3>
                  </div>

                  <p className="mt-2 text-xs leading-relaxed text-[var(--ink-muted)]">
                    {item.summary}
                  </p>
                </motion.div>
              </SpotlightCard>
            );
          })}
        </div>
      </div>
    </section>
  );
}
