import { motion, useReducedMotion } from 'motion/react';
import { Download } from 'lucide-react';
import { BINARY_STATS } from '../data/wallData';
import { SPRING_MASCOT } from '../lib/motionTokens';

export function FooterCta() {
  const reduceMotion = useReducedMotion();

  return (
    <footer id="download" className="border-t border-white/[0.07] pb-12 pt-20 sm:pt-24">
      <div className="mx-auto max-w-5xl px-4">
        <div className="flex flex-col items-center text-center">
          <motion.img
            src="/brand/chalzwall-logo.png"
            alt="ChalzWall"
            width={64}
            height={64}
            whileHover={reduceMotion ? undefined : { rotate: -4, scale: 1.04 }}
            transition={SPRING_MASCOT}
            className="mb-5 h-16 w-16 select-none object-contain drop-shadow-[0_14px_34px_rgba(0,0,0,0.65)]"
          />

          <h2 className="text-2xl font-bold tracking-[-0.03em] text-zinc-100 sm:text-4xl">
            Run ChalzWall on your desktop.
          </h2>
          <p className="mt-2.5 max-w-md text-sm text-zinc-400">
            Single <code className="font-mono-tabular text-zinc-200">ChalzWall.exe</code> with{' '}
            <code className="font-mono-tabular text-zinc-200">0 MB</code> closed-UI teardown and
            smart auto-pause.
          </p>

          <div className="mt-8 flex flex-col items-center">
            <a
              href={BINARY_STATS.downloadHref}
              download={BINARY_STATS.downloadFilename}
              className="inline-flex items-center gap-2 rounded-full bg-[#E4E4E7] px-5 py-2.5 text-sm font-semibold text-[#08090B] shadow-[0_12px_32px_rgba(0,0,0,0.65)] motion-safe:transition-colors motion-safe:duration-150 hover:bg-white motion-safe:active:scale-[0.98]"
            >
              <Download className="h-4 w-4 stroke-[2.3]" />
              <span>Download for Windows</span>
            </a>

            <p className="mt-3.5 text-xs text-zinc-500">
              {BINARY_STATS.exeSizeLabel} · {BINARY_STATS.license} Unsigned Release —{' '}
              <a
                href={BINARY_STATS.releaseHref}
                target="_blank"
                rel="noopener noreferrer"
                className="text-zinc-400 underline decoration-white/20 underline-offset-2 transition-colors hover:text-zinc-200"
              >
                verify SHA-256 on GitHub Releases
              </a>
              .
            </p>
          </div>
        </div>

        <div className="mt-16 flex flex-col items-center justify-between gap-2 border-t border-white/[0.07] pt-6 text-xs text-zinc-500 sm:flex-row">
          <div className="flex items-center gap-2 text-zinc-400">
            <img
              src="/brand/chalzwall-logo.png"
              alt=""
              width={18}
              height={18}
              className="h-[18px] w-[18px] object-contain"
            />
            <span className="font-medium text-zinc-300">ChalzWall</span>
            <span>· Built for Windows</span>
          </div>

          <div className="flex flex-wrap items-center justify-center gap-3 text-zinc-400">
            <a
              href={BINARY_STATS.repoHref}
              target="_blank"
              rel="noopener noreferrer"
              className="transition-colors duration-150 hover:text-zinc-100"
            >
              GitHub
            </a>
            <span aria-hidden="true" className="text-zinc-600">·</span>
            <a
              href={`${BINARY_STATS.repoHref}/blob/main/PRIVACY.md`}
              target="_blank"
              rel="noopener noreferrer"
              className="transition-colors duration-150 hover:text-zinc-100"
            >
              Privacy
            </a>
            <span aria-hidden="true" className="text-zinc-600">·</span>
            <a
              href={BINARY_STATS.licenseHref}
              target="_blank"
              rel="noopener noreferrer"
              className="transition-colors duration-150 hover:text-zinc-100"
            >
              {BINARY_STATS.license}
            </a>
            <span aria-hidden="true" className="text-zinc-600">·</span>
            <span className="text-zinc-500">© 2026 ChalzWall</span>
          </div>
        </div>
      </div>
    </footer>
  );
}
