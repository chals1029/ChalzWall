import { useState } from 'react';
import { Monitor, Shield, Sparkles } from 'lucide-react';
import {
  BINARY_STATS,
  CARGO_MANIFEST_LINES,
  MASCOT_SUITE,
  type FitMode,
  type MascotSuiteItem,
  type MonitorTarget,
} from '../data/wallData';

const FIT_OPTIONS: readonly { id: FitMode; label: string; desc: string }[] = [
  { id: 'fill', label: 'Fill', desc: 'Uniform scale-to-cover with centered crop' },
  { id: 'fit', label: 'Fit', desc: 'Aspect-true letterbox preserving full frame' },
  { id: 'stretch', label: 'Stretch', desc: 'Direct edge-to-edge monitor matrix' },
] as const;

const MONITOR_OPTIONS: readonly { id: MonitorTarget; label: string }[] = [
  { id: 'all', label: 'All Monitors' },
  { id: 'primary', label: 'Primary Only' },
  { id: 'display2', label: 'Display 2' },
] as const;

export function EngineFeatures() {
  const [fitMode, setFitMode] = useState<FitMode>('fill');
  const [monitorTarget, setMonitorTarget] = useState<MonitorTarget>('all');
  const [selectedMascot, setSelectedMascot] = useState<MascotSuiteItem>(MASCOT_SUITE[0]);

  const activeFit = FIT_OPTIONS.find((f) => f.id === fitMode) ?? FIT_OPTIONS[0];
  const cargoManifestText = CARGO_MANIFEST_LINES.join('\n');

  return (
    <section id="craft" className="border-t border-white/[0.08] py-20 sm:py-24">
      <div className="mx-auto max-w-5xl px-4 sm:px-6">
        <div className="mb-10 max-w-2xl">
          <h2 className="text-2xl font-bold tracking-[-0.03em] text-[#F4F6FB] sm:text-4xl">
            Engineered down to the Win32 handle.
          </h2>
          <p className="mt-2 text-sm text-[#9EA6B5]">
            Built for mixed-DPI displays, Windows 11 24H2+ raised desktops, embedded branding, and verifiable zero-telemetry Rust builds.
          </p>
        </div>

        {/* 2x2 Open-Canvas Hairline Grid */}
        <div className="grid grid-cols-1 border-y border-white/[0.08] md:grid-cols-2">
          {/* Quadrant 1: Aspect-True Fit Modes */}
          <div className="border-b border-white/[0.08] py-8 md:border-r md:pr-8">
            <div className="flex items-center justify-between gap-2">
              <h3 className="text-base font-semibold text-[#F4F6FB]">
                Aspect-True Fit Modes
              </h3>
              <span className="font-mono-tabular text-[11px] text-[#7CE4FF]">
                Fill · Fit · Stretch
              </span>
            </div>
            <p className="mt-1.5 text-xs leading-relaxed text-[#9EA6B5]">
              DirectComposition visual transform handles 16:9 and 21:9 ultrawide aspect ratios without re-encoding.
            </p>

            <div role="group" aria-label="Fit mode selection" className="mt-5 flex flex-wrap gap-1.5">
              {FIT_OPTIONS.map((opt) => {
                const active = opt.id === fitMode;
                return (
                  <button
                    key={opt.id}
                    type="button"
                    aria-pressed={active}
                    onClick={() => setFitMode(opt.id)}
                    className={`min-h-[38px] rounded-full px-3.5 text-xs font-medium transition-colors duration-150 motion-safe:active:scale-[0.97] ${
                      active
                        ? 'bg-[#EAEFF6] text-[#08090B]'
                        : 'border border-white/10 bg-[#0D0F13] text-[#9EA6B5] hover:text-[#F4F6FB]'
                    }`}
                  >
                    {opt.label}
                  </button>
                );
              })}
            </div>

            {/* Live 21:9 / 16:9 monitor preview schematic */}
            <div className="mt-5 rounded-xl border border-white/[0.08] bg-[#0B0D11] p-4">
              <div className="mx-auto flex aspect-[21/9] w-full max-w-[320px] items-center justify-center overflow-hidden rounded-lg border border-white/15 bg-[#050709] p-1">
                <div
                  className={`relative flex h-full items-center justify-center overflow-hidden rounded-[4px] border border-[#58B8FF]/45 bg-gradient-to-br from-[#0B2332] via-[#0F3147] to-[#081520] motion-safe:transition-[width,transform] motion-safe:duration-200 motion-safe:ease-[cubic-bezier(0.23,1,0.32,1)] ${
                    fitMode === 'fit' ? 'w-[74%]' : 'w-full'
                  }`}
                >
                  <div
                    className={`h-7 w-7 rounded-full border border-[#7CE4FF]/60 bg-[#7CE4FF]/20 motion-safe:transition-transform motion-safe:duration-200 ${
                      fitMode === 'stretch' ? 'scale-x-[1.45]' : 'scale-x-100'
                    }`}
                  />
                  <span className="font-mono-tabular absolute bottom-1.5 right-2 text-[10px] text-[#7CE4FF]">
                    {fitMode === 'fit'
                      ? '16:9 inside 21:9'
                      : fitMode === 'stretch'
                        ? 'XY Stretch'
                        : 'Cover Crop'}
                  </span>
                </div>
              </div>
              <p className="mt-2.5 text-center text-[11px] text-[#9EA6B5]">{activeFit.desc}</p>
            </div>
          </div>

          {/* Quadrant 2: Multi-Monitor & Win11 24H2+ Host */}
          <div className="border-b border-white/[0.08] py-8 md:pl-8">
            <div className="flex items-center justify-between gap-2">
              <h3 className="text-base font-semibold text-[#F4F6FB]">
                Multi-Monitor &amp; Win11 24H2+ Host
              </h3>
              <Monitor className="h-4 w-4 text-[#58B8FF]" />
            </div>
            <p className="mt-1.5 text-xs leading-relaxed text-[#9EA6B5]">
              PerMonitorV2 DPI aware across heterogeneous setups, with native support for both Windows 11 24H2+ Progman and classic WorkerW.
            </p>

            <div
              role="group"
              aria-label="Monitor targeting selection"
              className="mt-5 flex flex-wrap gap-1.5"
            >
              {MONITOR_OPTIONS.map((opt) => {
                const active = opt.id === monitorTarget;
                return (
                  <button
                    key={opt.id}
                    type="button"
                    aria-pressed={active}
                    onClick={() => setMonitorTarget(opt.id)}
                    className={`min-h-[38px] rounded-full px-3.5 text-xs font-medium transition-colors duration-150 motion-safe:active:scale-[0.97] ${
                      active
                        ? 'bg-[#EAEFF6] text-[#08090B]'
                        : 'border border-white/10 bg-[#0D0F13] text-[#9EA6B5] hover:text-[#F4F6FB]'
                    }`}
                  >
                    {opt.label}
                  </button>
                );
              })}
            </div>

            <div className="mt-5 rounded-xl border border-white/[0.08] bg-[#0B0D11] p-4">
              <div className="grid grid-cols-[1.25fr_0.9fr] items-end gap-3">
                <div
                  className={`flex aspect-video flex-col justify-between rounded-lg border p-2.5 transition-colors duration-150 ${
                    monitorTarget === 'all' || monitorTarget === 'primary'
                      ? 'border-[#7CE4FF]/60 bg-gradient-to-br from-[#0A202E] to-[#08121B]'
                      : 'border-white/10 bg-[#0D0F13] opacity-50'
                  }`}
                >
                  <span className="font-mono-tabular text-[10px] text-[#F4F6FB]">
                    Display 1 · 150% DPI
                  </span>
                  <span className="font-mono-tabular text-[10px] text-[#7CE4FF]">
                    {monitorTarget === 'all' || monitorTarget === 'primary'
                      ? '● DComp Active'
                      : '○ Desktop Native'}
                  </span>
                </div>

                <div
                  className={`flex aspect-[16/10] flex-col justify-between rounded-lg border p-2 transition-colors duration-150 ${
                    monitorTarget === 'all' || monitorTarget === 'display2'
                      ? 'border-[#58B8FF]/60 bg-gradient-to-br from-[#0B1C2E] to-[#08101A]'
                      : 'border-white/10 bg-[#0D0F13] opacity-50'
                  }`}
                >
                  <span className="font-mono-tabular text-[10px] text-[#F4F6FB]">
                    Display 2 · 100%
                  </span>
                  <span className="font-mono-tabular text-[10px] text-[#58B8FF]">
                    {monitorTarget === 'all' || monitorTarget === 'display2'
                      ? '● DComp Active'
                      : '○ Desktop Native'}
                  </span>
                </div>
              </div>

              <div className="mt-3.5 flex flex-wrap gap-2">
                <span className="font-mono-tabular rounded-md border border-[#34D399]/30 bg-[#34D399]/10 px-2.5 py-1 text-[10px] font-medium text-[#34D399]">
                  Progman (Build ≥ 26100)
                </span>
                <span className="font-mono-tabular rounded-md border border-white/10 bg-white/[0.04] px-2.5 py-1 text-[10px] text-[#9EA6B5]">
                  WorkerW Fallback
                </span>
                <span className="font-mono-tabular rounded-md border border-white/10 bg-white/[0.04] px-2.5 py-1 text-[10px] text-[#9EA6B5]">
                  PerMonitorV2
                </span>
              </div>
            </div>
          </div>

          {/* Quadrant 3: Embedded 5-Mascot Icon Suite */}
          <div className="border-b border-white/[0.08] py-8 md:border-b-0 md:border-r md:pr-8">
            <div className="flex items-center justify-between gap-2">
              <h3 className="text-base font-semibold text-[#F4F6FB]">
                Embedded 5-Mascot Icon Suite
              </h3>
              <span className="font-mono-tabular text-[11px] text-[#7CE4FF]">
                include_bytes!
              </span>
            </div>
            <p className="mt-1.5 text-xs leading-relaxed text-[#9EA6B5]">
              All five custom mascots live inside the compiled {BINARY_STATS.exeSizeLabel} binary—no external icon folders or asset packs required.
            </p>

            <div
              role="group"
              aria-label="Inspect embedded mascot assets"
              className="mt-5 flex flex-wrap items-center gap-2.5"
            >
              {MASCOT_SUITE.map((item) => {
                const active = item.id === selectedMascot.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    aria-pressed={active}
                    aria-label={item.name}
                    onClick={() => setSelectedMascot(item)}
                    className={`group flex min-h-[68px] min-w-[64px] flex-col items-center justify-center gap-1 rounded-2xl border px-2 py-2 transition-colors duration-150 motion-safe:active:scale-[0.96] ${
                      active
                        ? 'border-[#7CE4FF]/65 bg-[#141820]'
                        : 'border-white/[0.07] bg-[#0D0F13] hover:border-white/20'
                    }`}
                  >
                    <img
                      src={item.src}
                      alt={item.name}
                      width={52}
                      height={52}
                      className="h-[52px] w-[52px] object-contain"
                    />
                  </button>
                );
              })}
            </div>

            <div className="mt-4 rounded-xl border border-white/[0.08] bg-[#0B0D11] p-4">
              <div className="flex items-center justify-between gap-2">
                <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-[#F4F6FB]">
                  <Sparkles className="h-3.5 w-3.5 text-[#7CE4FF]" />
                  {selectedMascot.name}
                </span>
                <span className="font-mono-tabular text-[11px] text-[#9EA6B5]">
                  {selectedMascot.role}
                </span>
              </div>
              <p className="mt-1.5 text-xs leading-relaxed text-[#9EA6B5]">
                {selectedMascot.description}
              </p>
              <code className="font-mono-tabular mt-2.5 block truncate rounded-lg bg-[#08090B] px-3 py-1.5 text-[11px] text-[#7CE4FF]">
                {selectedMascot.embeddedSymbol}
              </code>
            </div>
          </div>

          {/* Quadrant 4: Zero-Telemetry Pure-Rust Build */}
          <div className="py-8 md:pl-8">
            <div className="flex items-center justify-between gap-2">
              <h3 className="text-base font-semibold text-[#F4F6FB]">
                Zero-Telemetry Pure-Rust Build
              </h3>
              <Shield className="h-4 w-4 text-[#34D399]" />
            </div>
            <p className="mt-1.5 text-xs leading-relaxed text-[#9EA6B5]">
              Zero telemetry, optional SHA-256 verified GitHub updates, zero shell command injection (
              <span className="font-mono-tabular text-[#F4F6FB]">ShellExecuteW</span> only), and auditable{' '}
              <span className="font-mono-tabular text-[#F4F6FB]">GPL-3.0-only</span> Rust source.
            </p>

            <div className="mt-5 overflow-hidden rounded-xl border border-white/[0.08] bg-[#0B0D11]">
              <div className="flex items-center justify-between border-b border-white/[0.07] bg-[#10141C] px-3.5 py-2">
                <span className="font-mono-tabular text-[11px] text-[#9EA6B5]">Cargo.toml</span>
                <span className="font-mono-tabular text-[10px] text-[#34D399]">GPL-3.0-only</span>
              </div>
              <pre className="font-mono-tabular overflow-x-auto p-3.5 text-[11px] leading-[1.65] text-[#9EA6B5]">
                <code className="text-[#F4F6FB]">{cargoManifestText}</code>
              </pre>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
