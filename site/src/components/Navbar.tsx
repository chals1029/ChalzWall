import { useEffect, useState } from 'react';
import { ArrowDown, ExternalLink, Menu, X } from 'lucide-react';
import { BINARY_STATS } from '../data/wallData';

const NAV_LINKS = [
  { href: '#stage', label: 'Stage' },
  { href: '#speed', label: 'Speed' },
  { href: '#architecture', label: 'Pipeline' },
  { href: '#craft', label: 'Craft' },
] as const;

export function Navbar() {
  const [scrolled, setScrolled] = useState(false);
  const [mobileOpen, setMobileOpen] = useState(false);

  useEffect(() => {
    const onScroll = () => {
      setScrolled(window.scrollY >= 24);
    };
    onScroll();
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => window.removeEventListener('scroll', onScroll);
  }, []);

  useEffect(() => {
    if (!mobileOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setMobileOpen(false);
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [mobileOpen]);

  return (
    <>
      <a
        href="#stage"
        className="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-[70] focus:inline-flex focus:min-h-[44px] focus:items-center focus:rounded-full focus:bg-[#EAEFF6] focus:px-4 focus:py-2 focus:text-xs focus:font-semibold focus:text-[#08090B] focus:shadow-lg"
      >
        Skip to interactive stage
      </a>

      <header
        className={`fixed inset-x-0 top-0 z-50 border-b transition-[background-color,border-color] duration-[180ms] ease-[cubic-bezier(0.23,1,0.32,1)] ${
          scrolled || mobileOpen
            ? 'border-white/[0.08] bg-[#0A0C10]/80 backdrop-blur-md'
            : 'border-transparent bg-transparent'
        }`}
      >
        <nav
          aria-label="Primary Navigation"
          className="mx-auto flex h-16 max-w-6xl items-center justify-between gap-3 px-4 sm:px-6"
        >
          <a
            href="#top"
            className="flex shrink-0 items-center gap-2.5 rounded-lg py-1 text-[15px] font-semibold tracking-tight text-[#F4F6FB] transition-opacity duration-150 hover:opacity-90"
          >
            <img
              src="/brand/chalzwall-logo.png"
              alt="ChalzWall"
              width={28}
              height={28}
              className="h-7 w-7 shrink-0 object-contain"
            />
            <span>ChalzWall</span>
          </a>

          <div className="hidden items-center gap-1 md:flex">
            {NAV_LINKS.map((link) => (
              <a
                key={link.href}
                href={link.href}
                className="rounded-full px-3.5 py-1.5 text-[13px] font-medium text-[#9EA6B5] transition-colors duration-150 hover:bg-white/[0.06] hover:text-[#F4F6FB]"
              >
                {link.label}
              </a>
            ))}
            <a
              href={BINARY_STATS.repoHref}
              target="_blank"
              rel="noopener noreferrer"
              className="inline-flex items-center gap-1 rounded-full px-3.5 py-1.5 text-[13px] font-medium text-[#9EA6B5] transition-colors duration-150 hover:bg-white/[0.06] hover:text-[#F4F6FB]"
            >
              <span>GitHub</span>
              <ExternalLink className="h-3 w-3 opacity-75" />
            </a>
          </div>

          <div className="flex shrink-0 items-center gap-2">
            <a
              href={BINARY_STATS.downloadHref}
              download={BINARY_STATS.downloadFilename}
              className="inline-flex min-h-[36px] shrink-0 items-center gap-1.5 rounded-full bg-[#EAEFF6] px-3.5 py-1.5 text-xs font-semibold text-[#08090B] shadow-[0_6px_20px_rgba(0,0,0,0.35)] transition-colors duration-150 ease-[cubic-bezier(0.23,1,0.32,1)] hover:bg-white motion-safe:transition-[background-color,transform] motion-safe:active:scale-[0.97]"
            >
              <ArrowDown className="h-3.5 w-3.5 shrink-0 stroke-[2.2]" />
              <span className="whitespace-nowrap">Download for Windows</span>
              <span className="font-mono-tabular hidden text-[10px] font-medium text-[#08090B]/70 sm:inline">
                · {BINARY_STATS.exeSizeLabel}
              </span>
            </a>

            <button
              type="button"
              onClick={() => setMobileOpen((open) => !open)}
              aria-expanded={mobileOpen}
              aria-controls="mobile-nav-menu"
              aria-label={mobileOpen ? 'Close navigation menu' : 'Open navigation menu'}
              className="inline-flex h-11 w-11 shrink-0 items-center justify-center rounded-full border border-white/10 bg-white/[0.04] text-[#F4F6FB] transition-colors duration-150 hover:bg-white/[0.08] motion-safe:active:scale-[0.97] md:hidden"
            >
              {mobileOpen ? <X className="h-5 w-5" /> : <Menu className="h-5 w-5" />}
            </button>
          </div>
        </nav>

        {mobileOpen && (
          <div
            id="mobile-nav-menu"
            className="border-t border-white/[0.08] bg-[#0A0C10]/95 px-4 pb-5 pt-3 backdrop-blur-xl md:hidden"
          >
            <div className="flex flex-col gap-1">
              {NAV_LINKS.map((link) => (
                <a
                  key={link.href}
                  href={link.href}
                  onClick={() => setMobileOpen(false)}
                  className="flex min-h-[44px] items-center rounded-xl px-3.5 text-sm font-medium text-[#F4F6FB] transition-colors duration-150 hover:bg-white/[0.06]"
                >
                  {link.label}
                </a>
              ))}
              <a
                href={BINARY_STATS.repoHref}
                target="_blank"
                rel="noopener noreferrer"
                onClick={() => setMobileOpen(false)}
                className="flex min-h-[44px] items-center gap-2 rounded-xl px-3.5 text-sm font-medium text-[#F4F6FB] transition-colors duration-150 hover:bg-white/[0.06]"
              >
                <span>GitHub Source</span>
                <ExternalLink className="h-3.5 w-3.5 text-[#9EA6B5]" />
              </a>
              <a
                href={BINARY_STATS.downloadHref}
                download={BINARY_STATS.downloadFilename}
                onClick={() => setMobileOpen(false)}
                className="flex min-h-[44px] items-center gap-2 rounded-xl px-3.5 text-sm font-semibold text-[#7CE4FF] transition-colors duration-150 hover:bg-white/[0.06]"
              >
                <ArrowDown className="h-4 w-4" />
                <span>
                  Download for Windows · {BINARY_STATS.version} · {BINARY_STATS.exeSizeLabel}
                </span>
              </a>
            </div>
          </div>
        )}
      </header>
    </>
  );
}
