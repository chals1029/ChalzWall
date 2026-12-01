import { motion, useReducedMotion } from 'motion/react';
import { Download } from 'lucide-react';
import { BINARY_STATS } from '../data/wallData';

const EASE_OUT = [0.23, 1, 0.32, 1] as const;

export function HeroWallpaperStage() {
  const prefersReduced = useReducedMotion() ?? false;

  return (
    <section
      id="top"
      className="relative mx-auto max-w-6xl px-4 pb-20 pt-28 sm:px-6 sm:pb-24 sm:pt-32"
    >
      <div className="mx-auto max-w-3xl text-center">
        <motion.div
          initial={prefersReduced ? { opacity: 0 } : { opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.42, ease: EASE_OUT }}
          className="mb-5 flex justify-center"
        >
          <motion.img
            src="/brand/chalzwall-logo.png"
            alt="ChalzWall emblem"
            width={64}
            height={64}
            whileHover={prefersReduced ? undefined : { rotate: -5, scale: 1.05 }}
            transition={{ type: 'spring', stiffness: 360, damping: 22 }}
            className="h-16 w-16 object-contain drop-shadow-[0_14px_34px_rgba(0,0,0,0.65)]"
          />
        </motion.div>

        <motion.h1
          initial={prefersReduced ? { opacity: 0 } : { opacity: 0, y: 12 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.45, delay: prefersReduced ? 0 : 0.04, ease: EASE_OUT }}
          className="text-balance font-bold leading-[0.98] tracking-[-0.035em] text-[#F5F7FB]"
          style={{ fontSize: 'clamp(2.6rem, 6vw, 5.1rem)' }}
        >
          Native live wallpapers for Windows.
        </motion.h1>

        <motion.p
          initial={prefersReduced ? { opacity: 0 } : { opacity: 0, y: 8 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.42, delay: prefersReduced ? 0 : 0.08, ease: EASE_OUT }}
          className="mx-auto mt-5 max-w-xl text-[15px] leading-relaxed text-[#9EA3B0] sm:text-[16px]"
        >
          Pure Rust on Media Foundation DXVA and DirectComposition. Single {BINARY_STATS.exeSizeLabel} executable with zero Chromium bloat.
        </motion.p>

        <motion.div
          initial={prefersReduced ? { opacity: 0 } : { opacity: 0, y: 8 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.42, delay: prefersReduced ? 0 : 0.12, ease: EASE_OUT }}
          className="mt-8 flex flex-col items-center gap-3"
        >
          <div className="flex flex-wrap items-center justify-center gap-2.5">
            <a
              href={BINARY_STATS.downloadHref}
              download={BINARY_STATS.downloadFilename}
              className="inline-flex items-center gap-2 rounded-full bg-[#E4E4E7] px-5 py-2.5 text-sm font-semibold text-[#08090B] shadow-[0_10px_30px_rgba(228,228,231,0.14)] transition-[background-color] duration-150 ease-[cubic-bezier(0.23,1,0.32,1)] hover:bg-white motion-safe:transition-[background-color,transform] motion-safe:active:scale-[0.97]"
            >
              <Download className="h-4 w-4 stroke-[2.3]" />
              <span>Download for Windows</span>
            </a>

            <a
              href={BINARY_STATS.repoHref}
              target="_blank"
              rel="noopener noreferrer"
              className="inline-flex items-center gap-2 rounded-full border border-white/12 bg-white/[0.04] px-4 py-2.5 text-sm font-medium text-[#E4E4E7] transition-colors duration-150 hover:border-white/25 hover:bg-white/[0.08] motion-safe:active:scale-[0.97]"
            >
              <span>GitHub</span>
            </a>
          </div>

          <span className="font-mono-tabular text-[11px] text-[#7D8494]">
            Windows 10/11 · {BINARY_STATS.exeSizeLabel} · {BINARY_STATS.license}
          </span>
        </motion.div>
      </div>
    </section>
  );
}
