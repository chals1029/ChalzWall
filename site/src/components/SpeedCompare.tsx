import { useRef, useState, type KeyboardEvent } from 'react';
import { motion, useInView, useReducedMotion } from 'motion/react';
import { Check, Cpu, Layers, RotateCcw, ShieldCheck } from 'lucide-react';
import {
  BINARY_STATS,
  OPERATING_PROFILES,
  SPEC_MATRIX_ROWS,
  VERIFIED_STATE_LANES,
  type ProfileId,
} from '../data/wallData';
import {
  COMPARE_COMPETITOR_TRANSITION,
  REDUCED_INSTANT,
  SPRING_BAR,
  SPRING_MASCOT,
} from '../lib/motionTokens';

const TONE_CLASSES = {
  emerald: {
    dot: 'bg-[#34D399]',
    bar: 'bg-[#34D399]',
    text: 'text-[#34D399]',
  },
  ice: {
    dot: 'bg-[#7CE4FF]',
    bar: 'bg-gradient-to-r from-[#58B8FF] to-[#7CE4FF] shadow-[0_0_16px_rgba(124,228,255,0.42)]',
    text: 'text-[#7CE4FF]',
  },
  cyan: {
    dot: 'bg-[#58B8FF]',
    bar: 'bg-[#58B8FF]/80',
    text: 'text-[#58B8FF]',
  },
  slate: {
    dot: 'bg-[#94A3B8]',
    bar: 'bg-[#2C3340]',
    text: 'text-[#9EA6B5]',
  },
} as const;

export function SpeedCompare() {
  const [profileId, setProfileId] = useState<ProfileId>('1080p-closed');
  const [raceRun, setRaceRun] = useState(0);
  const sectionRef = useRef<HTMLElement | null>(null);
  const tabRefs = useRef<(HTMLButtonElement | null)[]>([]);
  const isInView = useInView(sectionRef, { once: true, amount: 0.15 });
  const reduceMotion = useReducedMotion();

  const activeRun = Boolean(reduceMotion) || isInView || raceRun > 0;
  const activeProfile =
    OPERATING_PROFILES.find((p) => p.id === profileId) ?? OPERATING_PROFILES[0];

  const handleProfileKeyDown = (e: KeyboardEvent<HTMLButtonElement>, idx: number) => {
    let nextIdx: number | null = null;
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') {
      nextIdx = (idx + 1) % OPERATING_PROFILES.length;
    } else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') {
      nextIdx = (idx - 1 + OPERATING_PROFILES.length) % OPERATING_PROFILES.length;
    } else if (e.key === 'Home') {
      nextIdx = 0;
    } else if (e.key === 'End') {
      nextIdx = OPERATING_PROFILES.length - 1;
    }

    if (nextIdx !== null) {
      e.preventDefault();
      setProfileId(OPERATING_PROFILES[nextIdx].id);
      tabRefs.current[nextIdx]?.focus();
    }
  };

  return (
    <section
      ref={sectionRef}
      id="speed"
      className="border-t border-white/[0.08] py-20 sm:py-24"
    >
      <div className="mx-auto max-w-5xl px-4 sm:px-6">
        {/* Header */}
        <div className="mb-12 flex flex-col items-start justify-between gap-5 sm:flex-row sm:items-end">
          <div className="flex items-center gap-4">
            <motion.img
              src="/brand/chalzwall-icon-power.png"
              alt="ChalzWall Performance Mascot"
              width={48}
              height={48}
              whileHover={reduceMotion ? undefined : { rotate: -5, scale: 1.05 }}
              transition={SPRING_MASCOT}
              className="h-12 w-12 shrink-0 object-contain drop-shadow-[0_10px_24px_rgba(0,0,0,0.65)]"
            />
            <div>
              <h2 className="text-2xl font-bold tracking-[-0.03em] text-[#F4F6FB] sm:text-4xl">
                {BINARY_STATS.exeSizeLabel} binary. Zero browser overhead.
              </h2>
              <p className="mt-1.5 text-sm text-[#9EA6B5]">
                Verified ChalzWall binary &amp; runtime targets versus Chromium/CEF and .NET/WebView2 + mpv architectures.
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={() => setRaceRun((c) => c + 1)}
            aria-label="Replay footprint bars"
            title="Replay comparison"
            className="inline-flex min-h-[44px] shrink-0 items-center gap-2 rounded-full border border-white/10 bg-[#0D0F13] px-4 text-xs font-medium text-[#9EA6B5] transition-colors duration-150 hover:border-white/25 hover:text-[#F4F6FB] motion-safe:active:scale-[0.97]"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            <span>Replay</span>
          </button>
        </div>

        {/* GPU scaleX Verified ChalzWall State Lanes */}
        <div className="border-y border-white/[0.08] py-8">
          <div className="mb-5 flex flex-wrap items-baseline justify-between gap-2">
            <h3 className="text-sm font-semibold tracking-[-0.01em] text-[#F4F6FB]">
              ChalzWall Measured Binary &amp; Runtime States
            </h3>
            <span className="font-mono-tabular text-[11px] text-[#7C8596]">
              Scale relative to 4K DXVA buffer ceiling (~100–150 MB)
            </span>
          </div>

          <div className="space-y-6">
            {VERIFIED_STATE_LANES.map((item) => {
              const tone = TONE_CLASSES[item.tone];
              return (
                <div
                  key={item.id}
                  className="grid grid-cols-1 items-center gap-2.5 md:grid-cols-[210px_1fr_220px] md:gap-4"
                >
                  <div className="flex items-center justify-between gap-2 md:block">
                    <div className="flex items-center gap-2">
                      <span className={`h-2 w-2 shrink-0 rounded-full ${tone.dot}`} />
                      <span className="text-sm font-semibold text-[#F4F6FB]">
                        {item.label}
                      </span>
                    </div>
                    <span className="font-mono-tabular block text-[11px] text-[#7C8596] md:mt-0.5 md:pl-4">
                      {item.tag}
                    </span>
                  </div>

                  <div className="relative flex h-8 items-center">
                    <div className="relative h-2.5 w-full rounded-full bg-white/[0.05]">
                      <div
                        className="h-full"
                        style={{ width: `${item.barPct}%` }}
                      >
                        <motion.div
                          key={`${item.id}-${raceRun}`}
                          style={{ originX: 0 }}
                          initial={reduceMotion ? false : { scaleX: 0 }}
                          animate={{ scaleX: activeRun && item.barPct > 0 ? 1 : 0 }}
                          transition={
                            reduceMotion
                              ? REDUCED_INSTANT
                              : item.highlight
                                ? SPRING_BAR
                                : COMPARE_COMPETITOR_TRANSITION
                          }
                          className={`h-full w-full rounded-full ${tone.bar}`}
                        />
                      </div>

                      {item.highlight && (
                        <div
                          className="pointer-events-none absolute inset-y-0 left-0"
                          style={{ width: `${item.barPct}%` }}
                        >
                          <motion.div
                            key={`logo-tip-${raceRun}`}
                            initial={reduceMotion ? false : { x: '-100%' }}
                            animate={{ x: activeRun ? '0%' : '-100%' }}
                            transition={reduceMotion ? REDUCED_INSTANT : SPRING_BAR}
                            className="relative h-full w-full"
                          >
                            <img
                              src="/brand/chalzwall-logo.png"
                              alt=""
                              width={24}
                              height={24}
                              className="absolute -top-[19px] right-0 h-6 w-6 translate-x-1/2 object-contain drop-shadow-[0_6px_10px_rgba(0,0,0,0.85)]"
                            />
                          </motion.div>
                        </div>
                      )}
                    </div>
                  </div>

                  <div className="md:text-right">
                    <span className={`font-mono-tabular block text-xs font-semibold ${tone.text}`}>
                      {item.valueLabel}
                    </span>
                    <span className="mt-0.5 block text-[11px] text-[#7C8596]">
                      {item.detailNote}
                    </span>
                  </div>
                </div>
              );
            })}
          </div>
        </div>

        {/* Interactive Operating Profile Switcher (WAI-ARIA APG Tabs) */}
        <div className="mt-10">
          <div className="mb-4 flex flex-col items-start justify-between gap-3 sm:flex-row sm:items-center">
            <div>
              <h3 className="text-sm font-semibold text-[#F4F6FB]">
                ChalzWall Operating Profiles
              </h3>
              <p className="text-xs text-[#7C8596]">
                Inspect verified runtime targets across playback and occlusion states.
              </p>
            </div>

            <div
              role="tablist"
              aria-label="ChalzWall operating profiles"
              className="flex w-full flex-wrap gap-1.5 rounded-2xl border border-white/[0.08] bg-[#0D0F13] p-1 sm:w-auto sm:rounded-full"
            >
              {OPERATING_PROFILES.map((profile, idx) => {
                const selected = profile.id === profileId;
                return (
                  <button
                    key={profile.id}
                    ref={(el) => {
                      tabRefs.current[idx] = el;
                    }}
                    type="button"
                    role="tab"
                    id={`profile-tab-${profile.id}`}
                    aria-selected={selected}
                    aria-controls="profile-panel"
                    tabIndex={selected ? 0 : -1}
                    onClick={() => setProfileId(profile.id)}
                    onKeyDown={(e) => handleProfileKeyDown(e, idx)}
                    className={`min-h-[38px] flex-1 rounded-full px-3.5 py-1.5 text-xs font-medium transition-colors duration-150 motion-safe:active:scale-[0.97] sm:flex-initial ${
                      selected
                        ? 'bg-[#EAEFF6] text-[#08090B] shadow-sm'
                        : 'text-[#9EA6B5] hover:text-[#F4F6FB]'
                    }`}
                  >
                    {profile.shortLabel}
                  </button>
                );
              })}
            </div>
          </div>

          <div
            role="tabpanel"
            id="profile-panel"
            aria-labelledby={`profile-tab-${activeProfile.id}`}
            aria-live="polite"
            tabIndex={0}
            className="smoked-panel rounded-2xl p-5 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[#7CE4FF]/50 sm:p-6"
          >
            <div className="grid grid-cols-2 gap-4 sm:grid-cols-5">
              <div>
                <span className="text-[11px] font-medium uppercase tracking-wider text-[#7C8596]">
                  Working RAM
                </span>
                <p className="font-mono-tabular mt-1 text-base font-semibold text-[#F4F6FB]">
                  {activeProfile.ram}
                </p>
              </div>
              <div>
                <span className="text-[11px] font-medium uppercase tracking-wider text-[#7C8596]">
                  Closed UI RAM
                </span>
                <p className="font-mono-tabular mt-1 text-base font-semibold text-[#34D399]">
                  {activeProfile.closedUiOverhead}
                </p>
              </div>
              <div>
                <span className="text-[11px] font-medium uppercase tracking-wider text-[#7C8596]">
                  CPU Usage
                </span>
                <p className="font-mono-tabular mt-1 text-base font-semibold text-[#7CE4FF]">
                  {activeProfile.cpu}
                </p>
              </div>
              <div>
                <span className="text-[11px] font-medium uppercase tracking-wider text-[#7C8596]">
                  GPU Decode
                </span>
                <p className="font-mono-tabular mt-1 text-base font-semibold text-[#F4F6FB]">
                  {activeProfile.gpu}
                </p>
              </div>
              <div className="col-span-2 sm:col-span-1">
                <span className="text-[11px] font-medium uppercase tracking-wider text-[#7C8596]">
                  Child Processes
                </span>
                <p className="font-mono-tabular mt-1 text-base font-semibold text-[#58B8FF]">
                  {activeProfile.childProcesses}
                </p>
              </div>
            </div>

            <p className="mt-4 border-t border-white/[0.07] pt-3.5 text-xs leading-relaxed text-[#9EA6B5]">
              {activeProfile.note}
            </p>
          </div>
        </div>

        {/* 3-Column Factual Architecture Matrix (Zero Unsourced MB Numbers) */}
        <div className="mt-10 overflow-hidden rounded-2xl border border-white/[0.08] bg-[#0D0F13]">
          <div className="hidden grid-cols-[1.15fr_1fr_1fr_1fr] border-b border-white/[0.08] bg-[#141820]/70 px-5 py-3 text-[11px] font-semibold uppercase tracking-wider text-[#7C8596] md:grid">
            <span>Architecture Metric</span>
            <span className="text-[#7CE4FF]">ChalzWall</span>
            <span>WebView2 / .NET + mpv Stacks</span>
            <span>Chromium / CEF Stacks</span>
          </div>

          <div className="divide-y divide-white/[0.06]">
            {SPEC_MATRIX_ROWS.map((row) => (
              <div
                key={row.metric}
                className="grid grid-cols-1 gap-2 px-4 py-3.5 text-xs md:grid-cols-[1.15fr_1fr_1fr_1fr] md:items-center md:gap-4 md:px-5"
              >
                <span className="font-medium text-[#F4F6FB]">{row.metric}</span>

                <div className="flex items-center justify-between gap-2 md:block">
                  <span className="text-[11px] text-[#7C8596] md:hidden">ChalzWall</span>
                  <span className="font-mono-tabular font-semibold text-[#7CE4FF]">
                    {row.chalzwall}
                  </span>
                </div>

                <div className="flex items-center justify-between gap-2 md:block">
                  <span className="text-[11px] text-[#7C8596] md:hidden">WebView2 / .NET</span>
                  <span className="font-mono-tabular text-[#9EA6B5]">{row.webviewStacks}</span>
                </div>

                <div className="flex items-center justify-between gap-2 md:block">
                  <span className="text-[11px] text-[#7C8596] md:hidden">Chromium / CEF</span>
                  <span className="font-mono-tabular text-[#9EA6B5]">{row.cefStacks}</span>
                </div>
              </div>
            ))}
          </div>
        </div>

        {/* Verification badges & honest methodology footnote */}
        <div className="mt-6 grid grid-cols-1 gap-3 text-xs text-[#9EA6B5] sm:grid-cols-3">
          <div className="flex items-center gap-2">
            <Check className="h-4 w-4 shrink-0 text-[#34D399]" />
            <span>Zero Chromium, WebView2, or mpv</span>
          </div>
          <div className="flex items-center gap-2">
            <Layers className="h-4 w-4 shrink-0 text-[#7CE4FF]" />
            <span>IDXGIDevice3::Trim() on UI close</span>
          </div>
          <div className="flex items-center gap-2">
            <ShieldCheck className="h-4 w-4 shrink-0 text-[#58B8FF]" />
            <span>Zero telemetry · Optional SHA-256 updates</span>
          </div>
        </div>

        <p className="mt-4 flex items-start gap-2 text-[11px] leading-relaxed text-[#7C8596]">
          <Cpu className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[#7C8596]" />
          <span>
            Methodology: Binary size ({BINARY_STATS.exeBytes.toLocaleString('en-US')} bytes / {BINARY_STATS.exeSizeLabel}) is measured from the compiled{' '}
            <span className="font-mono-tabular text-[#9EA6B5]">ChalzWall.exe</span>{' '}
            {BINARY_STATS.version} release artifact. RAM &amp; CPU targets reflect native Media Foundation DXVA playback and vary by video resolution and GPU driver.
          </span>
        </p>
      </div>
    </section>
  );
}
