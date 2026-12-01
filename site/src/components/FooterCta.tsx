import { useState } from 'react';
import { ArrowDown, Check, Copy, ExternalLink, ShieldCheck, Terminal } from 'lucide-react';
import { BINARY_STATS } from '../data/wallData';

const BUILD_COMMAND =
  'cargo build --release\n# Output: target\\release\\ChalzWall.exe (687,616 B · 672 KB)';

export function FooterCta() {
  const [copiedBuild, setCopiedBuild] = useState(false);
  const [copiedSha, setCopiedSha] = useState(false);

  const handleCopyBuild = async () => {
    try {
      await navigator.clipboard.writeText('cargo build --release');
      setCopiedBuild(true);
      window.setTimeout(() => setCopiedBuild(false), 1800);
    } catch {
      setCopiedBuild(false);
    }
  };

  const handleCopySha = async () => {
    try {
      await navigator.clipboard.writeText(BINARY_STATS.sha256);
      setCopiedSha(true);
      window.setTimeout(() => setCopiedSha(false), 1800);
    } catch {
      setCopiedSha(false);
    }
  };

  return (
    <>
      <section
        id="download"
        className="relative overflow-hidden border-t border-white/[0.08] py-20 sm:py-24"
      >
        <div
          aria-hidden="true"
          className="pointer-events-none absolute left-1/2 top-0 h-[260px] w-[520px] -translate-x-1/2 rounded-full bg-[radial-gradient(ellipse_at_center,rgba(124,228,255,0.08)_0%,transparent_70%)] blur-2xl"
        />

        <div className="relative mx-auto flex max-w-3xl flex-col items-center px-4 text-center sm:px-6">
          <img
            src="/brand/chalzwall-logo.png"
            alt="ChalzWall"
            width={64}
            height={64}
            className="h-16 w-16 object-contain drop-shadow-[0_12px_28px_rgba(0,0,0,0.65)]"
          />

          <h2 className="mt-6 text-3xl font-bold tracking-[-0.03em] text-[#F4F6FB] sm:text-4xl">
            Download or build ChalzWall.
          </h2>

          <p className="mt-3 max-w-xl text-sm leading-relaxed text-[#9EA6B5] sm:text-base">
            Single portable {BINARY_STATS.exeSizeLabel} executable for Windows 10 &amp; 11 x64. Hardware DXVA decode, DirectComposition desktop layer, and 0 MB idle UI when closed.
          </p>

          {/* Primary Download & GitHub Release CTAs */}
          <div className="mt-7 flex w-full flex-col items-stretch justify-center gap-3 sm:w-auto sm:flex-row sm:items-center">
            <a
              href={BINARY_STATS.downloadHref}
              download={BINARY_STATS.downloadFilename}
              className="inline-flex min-h-[44px] items-center justify-center gap-2 rounded-full bg-[#EAEFF6] px-6 py-2.5 text-sm font-semibold text-[#08090B] shadow-[0_12px_32px_rgba(0,0,0,0.5)] transition-colors duration-150 ease-[cubic-bezier(0.23,1,0.32,1)] hover:bg-white motion-safe:transition-[background-color,transform] motion-safe:active:scale-[0.97]"
            >
              <ArrowDown className="h-4 w-4 shrink-0 stroke-[2.2]" />
              <span>
                Download for Windows ({BINARY_STATS.exeSizeLabel})
              </span>
            </a>

            <a
              href={BINARY_STATS.releaseHref}
              target="_blank"
              rel="noopener noreferrer"
              className="inline-flex min-h-[44px] items-center justify-center gap-2 rounded-full border border-white/[0.12] bg-[#0D0F13] px-5 py-2.5 text-sm font-medium text-[#F4F6FB] transition-colors duration-150 ease-[cubic-bezier(0.23,1,0.32,1)] hover:border-white/25 hover:bg-[#141820] motion-safe:transition-[background-color,border-color,transform] motion-safe:active:scale-[0.97]"
            >
              <span>GitHub Releases</span>
              <ExternalLink className="h-3.5 w-3.5 shrink-0 text-[#7CE4FF]" />
            </a>
          </div>

          {/* Exact Binary SHA-256 Verification Strip */}
          <div className="mt-4 flex w-full max-w-xl flex-wrap items-center justify-between gap-2 rounded-xl border border-white/[0.08] bg-[#0B0D11]/90 px-3.5 py-2.5 text-left">
            <div className="flex min-w-0 flex-1 items-center gap-2">
              <ShieldCheck className="h-4 w-4 shrink-0 text-[#34D399]" />
              <div className="min-w-0">
                <span className="block text-[10px] font-medium uppercase tracking-wider text-[#7C8596]">
                  SHA-256 ({BINARY_STATS.downloadFilename} · {BINARY_STATS.version})
                </span>
                <code className="font-mono-tabular block truncate text-[11px] text-[#F4F6FB]">
                  {BINARY_STATS.sha256}
                </code>
              </div>
            </div>
            <button
              type="button"
              onClick={handleCopySha}
              aria-label="Copy SHA-256 checksum"
              className="inline-flex min-h-[30px] shrink-0 items-center gap-1.5 rounded-full border border-white/10 bg-white/[0.05] px-2.5 text-[11px] font-medium text-[#F4F6FB] transition-colors duration-150 hover:border-white/25 hover:bg-white/[0.1] motion-safe:active:scale-[0.97]"
            >
              {copiedSha ? (
                <>
                  <Check className="h-3 w-3 text-[#34D399]" />
                  <span className="text-[#34D399]">Copied</span>
                </>
              ) : (
                <>
                  <Copy className="h-3 w-3 text-[#9EA6B5]" />
                  <span>Copy SHA-256</span>
                </>
              )}
            </button>
          </div>

          {/* Build & Release Card (GPL-3.0-only source parity) */}
          <div className="smoked-panel mt-5 w-full max-w-xl rounded-2xl p-5 text-left sm:p-6">
            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-white/[0.08] pb-3.5">
              <div className="flex items-center gap-2">
                <Terminal className="h-4 w-4 text-[#7CE4FF]" />
                <span className="text-sm font-semibold text-[#F4F6FB]">
                  Build from Rust Source
                </span>
              </div>
              <a
                href={BINARY_STATS.releaseHref}
                target="_blank"
                rel="noopener noreferrer"
                className="font-mono-tabular rounded-full border border-[#34D399]/30 bg-[#34D399]/10 px-2.5 py-0.5 text-[11px] font-medium text-[#34D399] transition-colors hover:border-[#34D399]/50"
              >
                {BINARY_STATS.version} · {BINARY_STATS.license}
              </a>
            </div>

            <div className="mt-4 grid grid-cols-3 gap-3 text-xs">
              <div>
                <span className="text-[10px] font-medium uppercase tracking-wider text-[#7C8596]">
                  Binary Size
                </span>
                <p className="font-mono-tabular mt-1 font-semibold text-[#7CE4FF]">
                  {BINARY_STATS.exeSizeLabel} ({BINARY_STATS.exeBytes.toLocaleString()} B)
                </p>
              </div>
              <div>
                <span className="text-[10px] font-medium uppercase tracking-wider text-[#7C8596]">
                  Target Platform
                </span>
                <p className="font-mono-tabular mt-1 font-semibold text-[#F4F6FB]">
                  Win10 / Win11 x64
                </p>
              </div>
              <div>
                <span className="text-[10px] font-medium uppercase tracking-wider text-[#7C8596]">
                  Child Processes
                </span>
                <p className="font-mono-tabular mt-1 font-semibold text-[#34D399]">
                  0 · Portable EXE
                </p>
              </div>
            </div>

            <div className="mt-4 overflow-hidden rounded-xl border border-white/[0.08] bg-[#08090B]">
              <div className="flex items-center justify-between border-b border-white/[0.07] bg-[#10141C] px-3.5 py-2">
                <span className="font-mono-tabular text-[11px] text-[#9EA6B5]">
                  Build from Rust source
                </span>
                <button
                  type="button"
                  onClick={handleCopyBuild}
                  aria-label="Copy cargo build command"
                  className="inline-flex min-h-[28px] items-center gap-1.5 rounded-full border border-white/10 bg-white/[0.05] px-2.5 text-[11px] font-medium text-[#F4F6FB] transition-colors duration-150 hover:border-white/25 hover:bg-white/[0.1] motion-safe:active:scale-[0.97]"
                >
                  {copiedBuild ? (
                    <>
                      <Check className="h-3 w-3 text-[#34D399]" />
                      <span className="text-[#34D399]">Copied</span>
                    </>
                  ) : (
                    <>
                      <Copy className="h-3 w-3 text-[#9EA6B5]" />
                      <span>Copy</span>
                    </>
                  )}
                </button>
              </div>
              <pre className="font-mono-tabular overflow-x-auto p-3.5 text-xs leading-relaxed text-[#F4F6FB]">
                <code>{BUILD_COMMAND}</code>
              </pre>
            </div>

            <p className="mt-3 text-[11px] leading-relaxed text-[#7C8596]">
              Distributed under{' '}
              <a
                href={BINARY_STATS.licenseHref}
                target="_blank"
                rel="noopener noreferrer"
                className="font-mono-tabular text-[#9EA6B5] underline decoration-white/20 underline-offset-4 transition-colors hover:text-[#7CE4FF]"
              >
                {BINARY_STATS.license}
              </a>
              . Source repository:{' '}
              <a
                href={BINARY_STATS.repoHref}
                target="_blank"
                rel="noopener noreferrer"
                className="font-mono-tabular text-[#9EA6B5] underline decoration-white/20 underline-offset-4 transition-colors hover:text-[#7CE4FF]"
              >
                github.com/chals1029/ChalzWall
              </a>
              .
            </p>
          </div>
        </div>
      </section>

      <footer className="border-t border-white/[0.07] py-7">
        <div className="mx-auto flex max-w-6xl flex-col items-center justify-between gap-3 px-4 text-xs text-[#7C8596] sm:flex-row sm:px-6">
          <div className="flex items-center gap-2">
            <img
              src="/brand/chalzwall-logo.png"
              alt=""
              width={18}
              height={18}
              className="h-[18px] w-[18px] object-contain"
            />
            <span className="font-medium text-[#9EA6B5]">ChalzWall</span>
            <span>· Pure-Rust live wallpaper engine</span>
          </div>

          <div className="flex flex-wrap items-center justify-center gap-x-5 gap-y-2">
            <a
              href={BINARY_STATS.repoHref}
              target="_blank"
              rel="noopener noreferrer"
              className="inline-flex min-h-[44px] items-center text-[#9EA6B5] transition-colors duration-150 hover:text-[#7CE4FF] sm:min-h-0"
            >
              Source
            </a>
            <a
              href={BINARY_STATS.releaseHref}
              target="_blank"
              rel="noopener noreferrer"
              className="inline-flex min-h-[44px] items-center text-[#9EA6B5] transition-colors duration-150 hover:text-[#7CE4FF] sm:min-h-0"
            >
              {BINARY_STATS.version} Release
            </a>
            <a
              href={BINARY_STATS.chalzDockHref}
              target="_blank"
              rel="noopener noreferrer"
              className="inline-flex min-h-[44px] items-center text-[#9EA6B5] transition-colors duration-150 hover:text-[#7CE4FF] sm:min-h-0"
            >
              ChalzDock
            </a>
            <a
              href={BINARY_STATS.licenseHref}
              target="_blank"
              rel="noopener noreferrer"
              className="font-mono-tabular inline-flex min-h-[44px] items-center text-[#9EA6B5] transition-colors duration-150 hover:text-[#7CE4FF] sm:min-h-0"
            >
              {BINARY_STATS.license}
            </a>
          </div>
        </div>
      </footer>
    </>
  );
}
