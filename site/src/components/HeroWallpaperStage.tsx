import { useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'motion/react';
import {
  ArrowDown,
  ExternalLink,
  Folder,
  Gamepad2,
  Layers,
  Monitor,
  Pause,
  Play,
  Plus,
  Sparkles,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react';
import {
  BINARY_STATS,
  WALLPAPER_SCENES,
  type FitMode,
  type MonitorTarget,
  type WallpaperSceneId,
} from '../data/wallData';
import { EASE_OUT_STRONG, UI_FAST } from '../lib/motionTokens';

type AppTab = 'library' | 'display' | 'performance' | 'general';

const APP_TABS: readonly {
  id: AppTab;
  label: string;
  iconSrc: string;
}[] = [
  { id: 'library', label: 'Library', iconSrc: '/brand/chalzwall-icon-library.png' },
  { id: 'display', label: 'Display', iconSrc: '/brand/chalzwall-icon-display.png' },
  { id: 'performance', label: 'Performance', iconSrc: '/brand/chalzwall-icon-power.png' },
  { id: 'general', label: 'General', iconSrc: '/brand/chalzwall-icon-settings.png' },
] as const;

const DESKTOP_ICONS = [
  { label: 'This PC', Icon: Monitor },
  { label: 'Projects', Icon: Folder },
  { label: 'Shaders', Icon: Sparkles },
] as const;

function drawSceneFrame(
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
  sceneId: WallpaperSceneId,
  fitMode: FitMode,
  t: number
) {
  ctx.clearRect(0, 0, width, height);
  ctx.fillStyle = '#04060A';
  ctx.fillRect(0, 0, width, height);

  const vx = 0;
  let vy = 0;
  const vw = width;
  let vh = height;

  if (fitMode === 'fit') {
    const barH = Math.max(18, height * 0.11);
    vy = barH;
    vh = height - barH * 2;
  }

  ctx.save();
  ctx.beginPath();
  ctx.rect(vx, vy, vw, vh);
  ctx.clip();

  if (fitMode === 'stretch') {
    ctx.translate(width * 0.5, height * 0.5);
    ctx.scale(1.14, 0.9);
    ctx.translate(-width * 0.5, -height * 0.5);
  }

  if (sceneId === 'borealis') {
    const sky = ctx.createLinearGradient(0, vy, 0, vy + vh);
    sky.addColorStop(0, '#040A12');
    sky.addColorStop(0.55, '#071826');
    sky.addColorStop(1, '#04090F');
    ctx.fillStyle = sky;
    ctx.fillRect(vx, vy, vw, vh);

    for (let i = 0; i < 42; i++) {
      const sx = (((i * 173 + 29) % 1000) / 1000) * vw + vx;
      const sy = (((i * 97 + 13) % 520) / 1000) * vh + vy;
      const twinkle = 0.28 + 0.32 * Math.sin(t * 1.1 + i * 1.7);
      ctx.fillStyle = `rgba(234, 239, 246, ${twinkle.toFixed(3)})`;
      ctx.fillRect(sx, sy, 1.4, 1.4);
    }

    const bands = [
      { color: 'rgba(124, 228, 255, 0.20)', amp: 34, freq: 0.005, speed: 0.7, yBase: 0.34 },
      { color: 'rgba(52, 211, 153, 0.16)', amp: 28, freq: 0.0065, speed: 0.52, yBase: 0.41 },
      { color: 'rgba(88, 184, 255, 0.18)', amp: 24, freq: 0.004, speed: 0.85, yBase: 0.28 },
    ];

    for (const band of bands) {
      ctx.beginPath();
      const baseY = vy + vh * band.yBase;
      ctx.moveTo(vx, baseY);
      for (let x = 0; x <= vw; x += 14) {
        const y =
          baseY +
          Math.sin(x * band.freq + t * band.speed) * band.amp +
          Math.cos(x * band.freq * 0.6 - t * 0.4) * (band.amp * 0.45);
        ctx.lineTo(vx + x, y);
      }
      ctx.lineTo(vx + vw, vy + vh * 0.78);
      ctx.lineTo(vx, vy + vh * 0.78);
      ctx.closePath();

      const grad = ctx.createLinearGradient(0, baseY - band.amp, 0, vy + vh * 0.76);
      grad.addColorStop(0, band.color);
      grad.addColorStop(1, 'rgba(4, 10, 18, 0)');
      ctx.fillStyle = grad;
      ctx.fill();
    }

    ctx.beginPath();
    ctx.moveTo(vx, vy + vh);
    const peaks = [
      [0, 0.74],
      [0.14, 0.61],
      [0.29, 0.7],
      [0.46, 0.54],
      [0.64, 0.67],
      [0.81, 0.58],
      [1, 0.69],
    ];
    for (const [px, py] of peaks) {
      ctx.lineTo(vx + vw * px, vy + vh * py);
    }
    ctx.lineTo(vx + vw, vy + vh);
    ctx.closePath();
    ctx.fillStyle = '#05080D';
    ctx.fill();
  } else if (sceneId === 'horizon') {
    const bg = ctx.createLinearGradient(0, vy, 0, vy + vh);
    bg.addColorStop(0, '#050912');
    bg.addColorStop(0.54, '#091B30');
    bg.addColorStop(1, '#04070D');
    ctx.fillStyle = bg;
    ctx.fillRect(vx, vy, vw, vh);

    const horizonY = vy + vh * 0.56;
    const pulse = 0.24 + 0.08 * Math.sin(t * 1.3);
    const glow = ctx.createRadialGradient(
      vx + vw * 0.5,
      horizonY,
      10,
      vx + vw * 0.5,
      horizonY,
      vw * 0.48
    );
    glow.addColorStop(0, `rgba(124, 228, 255, ${pulse.toFixed(3)})`);
    glow.addColorStop(0.5, 'rgba(88, 184, 255, 0.09)');
    glow.addColorStop(1, 'rgba(5, 9, 18, 0)');
    ctx.fillStyle = glow;
    ctx.fillRect(vx, vy, vw, vh);

    ctx.strokeStyle = 'rgba(124, 228, 255, 0.48)';
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    ctx.moveTo(vx, horizonY);
    ctx.lineTo(vx + vw, horizonY);
    ctx.stroke();

    ctx.strokeStyle = 'rgba(88, 184, 255, 0.18)';
    ctx.lineWidth = 1;
    const vanishX = vx + vw * 0.5;
    for (let i = -8; i <= 8; i++) {
      ctx.beginPath();
      ctx.moveTo(vanishX + i * (vw * 0.045), horizonY);
      ctx.lineTo(vanishX + i * (vw * 0.18), vy + vh);
      ctx.stroke();
    }

    const scroll = (t * 0.45) % 1;
    for (let row = 0; row < 9; row++) {
      const p = (row + scroll) / 9;
      const y = horizonY + Math.pow(p, 1.85) * (vy + vh - horizonY);
      ctx.beginPath();
      ctx.moveTo(vx, y);
      ctx.lineTo(vx + vw, y);
      ctx.stroke();
    }
  } else if (sceneId === 'caustics') {
    const sea = ctx.createLinearGradient(0, vy, 0, vy + vh);
    sea.addColorStop(0, '#04141B');
    sea.addColorStop(0.55, '#072430');
    sea.addColorStop(1, '#030B10');
    ctx.fillStyle = sea;
    ctx.fillRect(vx, vy, vw, vh);

    for (let i = 0; i < 7; i++) {
      const cx = vx + vw * (0.14 + 0.13 * i) + Math.sin(t * 0.6 + i) * 28;
      const cy = vy + vh * (0.35 + 0.12 * Math.cos(t * 0.5 + i * 1.3));
      const r = Math.min(vw, vh) * (0.22 + 0.05 * Math.sin(t * 0.7 + i));
      const cGrad = ctx.createRadialGradient(cx, cy, 4, cx, cy, r);
      cGrad.addColorStop(
        0,
        i % 2 === 0 ? 'rgba(124, 228, 255, 0.17)' : 'rgba(52, 211, 153, 0.14)'
      );
      cGrad.addColorStop(1, 'rgba(4, 20, 27, 0)');
      ctx.fillStyle = cGrad;
      ctx.beginPath();
      ctx.arc(cx, cy, r, 0, Math.PI * 2);
      ctx.fill();
    }

    ctx.strokeStyle = 'rgba(124, 228, 255, 0.12)';
    ctx.lineWidth = 1.1;
    for (let w = 0; w < 5; w++) {
      ctx.beginPath();
      const y0 = vy + vh * (0.24 + w * 0.14);
      for (let x = 0; x <= vw; x += 18) {
        const y = y0 + Math.sin(x * 0.011 + t * 0.9 + w) * 14;
        if (x === 0) ctx.moveTo(vx + x, y);
        else ctx.lineTo(vx + x, y);
      }
      ctx.stroke();
    }
  } else {
    const glass = ctx.createLinearGradient(0, vy, 0, vy + vh);
    glass.addColorStop(0, '#070A10');
    glass.addColorStop(0.55, '#0D1622');
    glass.addColorStop(1, '#05070B');
    ctx.fillStyle = glass;
    ctx.fillRect(vx, vy, vw, vh);

    const glow = ctx.createRadialGradient(
      vx + vw * 0.72,
      vy + vh * 0.25,
      10,
      vx + vw * 0.72,
      vy + vh * 0.25,
      vw * 0.42
    );
    glow.addColorStop(0, 'rgba(124, 228, 255, 0.12)');
    glow.addColorStop(1, 'rgba(7, 10, 16, 0)');
    ctx.fillStyle = glow;
    ctx.fillRect(vx, vy, vw, vh);

    ctx.lineWidth = 1;
    for (let i = 0; i < 58; i++) {
      const seed = (i * 197) % 1000;
      const speed = 150 + (i % 5) * 42;
      const rx = ((seed / 1000) * (vw + 120) - ((t * speed * 0.18) % 120)) % (vw + 80);
      const ry = ((i * 73 + t * speed) % (vh + 60)) - 30;
      const len = 18 + (i % 4) * 9;
      ctx.strokeStyle =
        i % 3 === 0 ? 'rgba(124, 228, 255, 0.28)' : 'rgba(234, 239, 246, 0.15)';
      ctx.beginPath();
      ctx.moveTo(vx + rx, vy + ry);
      ctx.lineTo(vx + rx - len * 0.22, vy + ry + len);
      ctx.stroke();
    }
  }

  ctx.restore();

  if (fitMode === 'fit') {
    const barH = Math.max(18, height * 0.11);
    ctx.fillStyle = '#030407';
    ctx.fillRect(0, 0, width, barH);
    ctx.fillRect(0, height - barH, width, barH);
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.12)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, barH);
    ctx.lineTo(width, barH);
    ctx.moveTo(0, height - barH);
    ctx.lineTo(width, height - barH);
    ctx.stroke();
  } else if (fitMode === 'stretch') {
    ctx.strokeStyle = 'rgba(124, 228, 255, 0.42)';
    ctx.lineWidth = 1.5;
    const m = 16;
    const arm = 12;
    ctx.beginPath();
    ctx.moveTo(m, m + arm);
    ctx.lineTo(m, m);
    ctx.lineTo(m + arm, m);
    ctx.moveTo(width - m - arm, m);
    ctx.lineTo(width - m, m);
    ctx.lineTo(width - m, m + arm);
    ctx.moveTo(m, height - m - arm - 40);
    ctx.lineTo(m, height - m - 40);
    ctx.lineTo(m + arm, height - m - 40);
    ctx.moveTo(width - m - arm, height - m - 40);
    ctx.lineTo(width - m, height - m - 40);
    ctx.lineTo(width - m, height - m - arm - 40);
    ctx.stroke();
  }
}

export function HeroWallpaperStage() {
  const reduceMotion = useReducedMotion();
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const tabRefs = useRef<(HTMLButtonElement | null)[]>([]);
  const timeRef = useRef(0);

  const [activeSceneId, setActiveSceneId] = useState<WallpaperSceneId>('borealis');
  const [fitMode, setFitMode] = useState<FitMode>('fill');
  const [monitorTarget, setMonitorTarget] = useState<MonitorTarget>('all');
  const [activeTab, setActiveTab] = useState<AppTab>('library');

  const [isPlaying, setIsPlaying] = useState(true);
  const [simulateGame, setSimulateGame] = useState(false);
  const [isMuted, setIsMuted] = useState(true);
  const [volume, setVolume] = useState(42);
  const [windowOpen, setWindowOpen] = useState(true);

  const [pauseOnMaximized, setPauseOnMaximized] = useState(true);
  const [pauseOnGame, setPauseOnGame] = useState(true);
  const [pauseOnBattery, setPauseOnBattery] = useState(true);
  const [pauseOnSessionLock, setPauseOnSessionLock] = useState(true);
  const [launchStartup, setLaunchStartup] = useState(true);
  const [muteDefault, setMuteDefault] = useState(true);
  const [configNotice, setConfigNotice] = useState<string | null>(null);

  const activeScene =
    WALLPAPER_SCENES.find((s) => s.id === activeSceneId) ?? WALLPAPER_SCENES[0];

  const isAutoPaused = simulateGame && pauseOnGame;
  const effectiveRunning = isPlaying && !isAutoPaused;

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const resize = () => {
      const parent = canvas.parentElement;
      if (!parent) return;
      const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
      const rect = parent.getBoundingClientRect();
      const w = Math.max(320, Math.floor(rect.width));
      const h = Math.max(220, Math.floor(rect.height));
      if (canvas.width !== Math.floor(w * dpr) || canvas.height !== Math.floor(h * dpr)) {
        canvas.width = Math.floor(w * dpr);
        canvas.height = Math.floor(h * dpr);
      }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      drawSceneFrame(ctx, w, h, activeSceneId, fitMode, timeRef.current);
    };

    resize();
    const observer = new ResizeObserver(resize);
    if (canvas.parentElement) observer.observe(canvas.parentElement);

    if (reduceMotion || !effectiveRunning) {
      return () => observer.disconnect();
    }

    let rafId = 0;
    let last = performance.now();

    const tick = (now: number) => {
      const dt = Math.min((now - last) / 1000, 0.05);
      last = now;
      timeRef.current += dt;

      if (canvas.parentElement) {
        const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
        const w = canvas.width / dpr;
        const h = canvas.height / dpr;
        drawSceneFrame(ctx, w, h, activeSceneId, fitMode, timeRef.current);
      }
      rafId = requestAnimationFrame(tick);
    };

    rafId = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(rafId);
      observer.disconnect();
    };
  }, [activeSceneId, fitMode, effectiveRunning, reduceMotion]);

  const handleTabKeyDown = (e: KeyboardEvent<HTMLButtonElement>, idx: number) => {
    let nextIdx: number | null = null;
    if (e.key === 'ArrowDown' || e.key === 'ArrowRight') {
      nextIdx = (idx + 1) % APP_TABS.length;
    } else if (e.key === 'ArrowUp' || e.key === 'ArrowLeft') {
      nextIdx = (idx - 1 + APP_TABS.length) % APP_TABS.length;
    } else if (e.key === 'Home') {
      nextIdx = 0;
    } else if (e.key === 'End') {
      nextIdx = APP_TABS.length - 1;
    }

    if (nextIdx !== null) {
      e.preventDefault();
      setActiveTab(APP_TABS[nextIdx].id);
      tabRefs.current[nextIdx]?.focus();
    }
  };

  const handleAddVideoDemo = () => {
    const nextIdx =
      (WALLPAPER_SCENES.findIndex((s) => s.id === activeSceneId) + 1) %
      WALLPAPER_SCENES.length;
    setActiveSceneId(WALLPAPER_SCENES[nextIdx].id);
  };

  const statusColor = isAutoPaused
    ? '#FBBF24'
    : effectiveRunning
      ? '#34D399'
      : '#94A3B8';

  const statusLabel = isAutoPaused
    ? 'Auto-Paused'
    : effectiveRunning
      ? 'Playing'
      : 'Paused';

  return (
    <section id="top" className="relative overflow-hidden pb-16 pt-24 sm:pb-24 sm:pt-28">
      <div
        aria-hidden="true"
        className="pointer-events-none absolute left-1/2 top-12 h-[340px] w-[680px] -translate-x-1/2 rounded-full bg-[radial-gradient(ellipse_at_center,rgba(124,228,255,0.085)_0%,rgba(88,184,255,0.035)_45%,transparent_72%)] blur-2xl"
      />

      {/* Above-the-fold Hero Header */}
      <motion.div
        initial={reduceMotion ? false : { opacity: 0, y: 10 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.42, ease: EASE_OUT_STRONG }}
        className="relative mx-auto flex max-w-4xl flex-col items-center px-4 text-center sm:px-6"
      >
        <div className="relative flex h-20 w-20 items-center justify-center">
          <div
            aria-hidden="true"
            className="absolute inset-0 rounded-full bg-[radial-gradient(circle,rgba(124,228,255,0.22)_0%,transparent_70%)] blur-md"
          />
          <img
            src="/brand/chalzwall-logo.png"
            alt="ChalzWall"
            width={64}
            height={64}
            className="relative h-16 w-16 object-contain drop-shadow-[0_12px_24px_rgba(0,0,0,0.7)]"
          />
        </div>

        <h1 className="mt-4 max-w-3xl text-4xl font-bold tracking-[-0.035em] text-[#F4F6FB] sm:text-5xl lg:text-[54px] lg:leading-[1.06]">
          Native live wallpapers for Windows 10 &amp; 11.
        </h1>

        <p className="mt-4 max-w-2xl text-sm leading-relaxed text-[#9EA6B5] sm:text-base">
          Pure Rust on Media Foundation DXVA and DirectComposition. Single 672 KB executable with 0 MB idle UI and zero Chromium, WebView2, or mpv bloat.
        </p>

        <div className="mt-7 flex w-full flex-col items-stretch justify-center gap-3 sm:w-auto sm:flex-row sm:items-center">
          <a
            href={BINARY_STATS.downloadHref}
            download={BINARY_STATS.downloadFilename}
            className="inline-flex min-h-[44px] items-center justify-center gap-2 rounded-full bg-[#EAEFF6] px-6 py-2.5 text-sm font-semibold text-[#08090B] shadow-[0_12px_32px_rgba(0,0,0,0.5)] transition-colors duration-150 ease-[cubic-bezier(0.23,1,0.32,1)] hover:bg-white motion-safe:transition-[background-color,transform] motion-safe:active:scale-[0.97]"
          >
            <ArrowDown className="h-4 w-4 shrink-0 stroke-[2.2]" />
            <span>
              Download for Windows · {BINARY_STATS.version} · {BINARY_STATS.exeSizeLabel}
            </span>
          </a>

          <a
            href={BINARY_STATS.repoHref}
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex min-h-[44px] items-center justify-center gap-2 rounded-full border border-white/[0.12] bg-[#0D0F13] px-5 py-2.5 text-sm font-medium text-[#F4F6FB] transition-colors duration-150 ease-[cubic-bezier(0.23,1,0.32,1)] hover:border-white/25 hover:bg-[#141820] motion-safe:transition-[background-color,border-color,transform] motion-safe:active:scale-[0.97]"
          >
            <ExternalLink className="h-4 w-4 shrink-0 text-[#7CE4FF]" />
            <span>GitHub Source</span>
          </a>

          <a
            href="#architecture"
            className="inline-flex min-h-[44px] items-center justify-center gap-2 rounded-full border border-white/[0.08] bg-transparent px-4 py-2.5 text-sm font-medium text-[#9EA6B5] transition-colors duration-150 ease-[cubic-bezier(0.23,1,0.32,1)] hover:border-white/20 hover:text-[#F4F6FB] motion-safe:transition-[background-color,border-color,transform] motion-safe:active:scale-[0.97]"
          >
            <Layers className="h-4 w-4 shrink-0 text-[#58B8FF]" />
            <span>Pipeline</span>
          </a>
        </div>

        <p className="font-mono-tabular mt-5 text-[11px] tracking-wide text-[#7C8596] sm:text-xs">
          Windows 10 &amp; 11 x64 ·{' '}
          <a
            href={BINARY_STATS.releaseHref}
            target="_blank"
            rel="noopener noreferrer"
            className="text-[#9EA6B5] underline decoration-white/20 underline-offset-4 transition-colors hover:text-[#7CE4FF]"
          >
            {BINARY_STATS.version}
          </a>{' '}
          · 672 KB portable EXE · 0 MB closed-UI RAM ·{' '}
          <a
            href={BINARY_STATS.licenseHref}
            target="_blank"
            rel="noopener noreferrer"
            className="text-[#9EA6B5] underline decoration-white/20 underline-offset-4 transition-colors hover:text-[#7CE4FF]"
          >
            {BINARY_STATS.license}
          </a>
        </p>
      </motion.div>

      {/* Live Interactive Desktop Stage */}
      <div id="stage" className="relative mx-auto mt-10 max-w-6xl px-3 sm:mt-12 sm:px-6">
        <div className="relative overflow-hidden rounded-[22px] border border-white/[0.13] bg-[#06080C] shadow-[0_32px_90px_rgba(0,0,0,0.78)]">
          <div className="relative min-h-[540px] w-full overflow-hidden pb-12 sm:min-h-[570px] sm:pb-10">
            {/* Layer A: Procedural 2D Canvas Preview (no video tags) */}
            <canvas
              ref={canvasRef}
              aria-label={`Interactive UI preview canvas: ${activeScene.filename}`}
              className="pointer-events-none absolute inset-0 h-full w-full"
            />

            {/* Layer B: Translucent Desktop Icons behind ChalzWall Window */}
            <div
              aria-hidden="true"
              className="pointer-events-none absolute left-4 top-4 z-[2] hidden flex-col gap-4 sm:flex"
            >
              {DESKTOP_ICONS.map(({ label, Icon }) => (
                <div
                  key={label}
                  className="flex w-16 flex-col items-center gap-1 rounded-lg px-1 py-1.5 text-center"
                >
                  <div className="flex h-9 w-9 items-center justify-center rounded-xl border border-white/15 bg-[#08090B]/45 backdrop-blur-sm">
                    <Icon className="h-4 w-4 text-[#EAEFF6]/85" />
                  </div>
                  <span className="text-[10px] font-medium text-[#F4F6FB]/85 drop-shadow-[0_1px_2px_rgba(0,0,0,0.9)]">
                    {label}
                  </span>
                </div>
              ))}
            </div>

            {simulateGame && (
              <div className="absolute right-4 top-4 z-[4] flex items-center gap-2 rounded-full border border-[#FBBF24]/35 bg-[#0A0C10]/85 px-3 py-1.5 backdrop-blur-md">
                <Gamepad2 className="h-3.5 w-3.5 text-[#FBBF24]" />
                <span className="font-mono-tabular text-[11px] font-medium text-[#FBBF24]">
                  {isAutoPaused
                    ? 'Fullscreen Game Active · 4×4 Occlusion → 0% GPU/CPU'
                    : 'Fullscreen Game Detected (Auto-Pause Disabled)'}
                </span>
              </div>
            )}

            {/* Layer C: Interactive 1:1 ChalzWall Smoked-Glass Window */}
            <div className="relative z-[5] flex min-h-[490px] items-center justify-center px-3 py-6 sm:min-h-[530px] sm:px-6 sm:py-8">
              <AnimatePresence mode="wait">
                {windowOpen ? (
                  <motion.div
                    key="chalzwall-window"
                    initial={reduceMotion ? { opacity: 0 } : { opacity: 0, scale: 0.97 }}
                    animate={reduceMotion ? { opacity: 1 } : { opacity: 1, scale: 1 }}
                    exit={reduceMotion ? { opacity: 0 } : { opacity: 0, scale: 0.97 }}
                    transition={{ duration: 0.15, ease: EASE_OUT_STRONG }}
                    className="w-full max-w-[780px] overflow-hidden rounded-[18px] border border-white/[0.14] shadow-[0_28px_72px_rgba(0,0,0,0.75)]"
                  >
                    {/* Titlebar strip */}
                    <div className="flex flex-wrap items-center justify-between gap-2 border-b border-white/[0.08] bg-[#0A0B0D]/95 px-3.5 py-2.5">
                      <div className="flex items-center gap-2">
                        <span
                          className="h-2 w-2 rounded-full"
                          style={{ backgroundColor: statusColor }}
                        />
                        <span className="font-mono-tabular text-[11px] text-[#9EA6B5]">
                          ChalzWall · {activeScene.filename}
                        </span>
                      </div>
                      <div className="flex items-center gap-2">
                        <span className="font-mono-tabular rounded-full border border-[#7CE4FF]/25 bg-[#7CE4FF]/10 px-2.5 py-0.5 text-[10px] font-medium text-[#7CE4FF]">
                          Interactive UI Preview
                        </span>
                        <button
                          type="button"
                          onClick={() => setWindowOpen(false)}
                          aria-label="Close ChalzWall window to inspect 0 MB idle UI"
                          title="Close UI (Destroy swapchain)"
                          className="inline-flex h-7 w-7 items-center justify-center rounded-full border border-white/10 bg-white/[0.05] text-[#9EA6B5] transition-colors duration-150 hover:border-white/25 hover:bg-white/[0.12] hover:text-[#F4F6FB] motion-safe:active:scale-95"
                        >
                          <X className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    </div>

                    {/* Two-Pane Desktop / Stacked Mobile Body */}
                    <div className="grid grid-cols-1 md:grid-cols-[200px_1fr]">
                      <aside className="glass-sidebar flex flex-col justify-between border-b border-white/[0.08] p-3 md:border-b-0 md:border-r">
                        <div>
                          <div className="flex items-center gap-2.5 px-1.5 pb-3">
                            <img
                              src="/brand/chalzwall-logo.png"
                              alt="ChalzWall"
                              width={36}
                              height={36}
                              className="h-9 w-9 shrink-0 object-contain"
                            />
                            <div className="min-w-0">
                              <div className="truncate text-sm font-semibold text-[#F4F6FB]">
                                ChalzWall
                              </div>
                              <div className="font-mono-tabular text-[10px] text-[#7C8596]">
                                {BINARY_STATS.version}
                              </div>
                            </div>
                          </div>

                          {/* WAI-ARIA APG Tabs */}
                          <div
                            role="tablist"
                            aria-label="ChalzWall settings tabs"
                            className="grid grid-cols-2 gap-1.5 md:grid-cols-1"
                          >
                            {APP_TABS.map((tab, idx) => {
                              const selected = tab.id === activeTab;
                              return (
                                <button
                                  key={tab.id}
                                  ref={(el) => {
                                    tabRefs.current[idx] = el;
                                  }}
                                  type="button"
                                  role="tab"
                                  id={`hero-tab-${tab.id}`}
                                  aria-selected={selected}
                                  aria-controls="hero-tabpanel"
                                  tabIndex={selected ? 0 : -1}
                                  onClick={() => setActiveTab(tab.id)}
                                  onKeyDown={(e) => handleTabKeyDown(e, idx)}
                                  className={`flex min-h-[44px] items-center gap-2.5 rounded-xl px-2.5 py-2 text-left text-xs font-medium transition-colors duration-150 motion-safe:active:scale-[0.98] ${
                                    selected
                                      ? 'bg-white/[0.11] text-[#F4F6FB] shadow-[inset_0_1px_0_rgba(255,255,255,0.08)]'
                                      : 'text-[#9EA6B5] hover:bg-white/[0.05] hover:text-[#F4F6FB]'
                                  }`}
                                >
                                  <img
                                    src={tab.iconSrc}
                                    alt=""
                                    width={22}
                                    height={22}
                                    className="h-[22px] w-[22px] shrink-0 object-contain"
                                  />
                                  <span className="truncate">{tab.label}</span>
                                </button>
                              );
                            })}
                          </div>
                        </div>

                        {/* Bottom Docked Status & Transport Card (factual states only) */}
                        <div className="mt-3 rounded-xl border border-white/[0.08] bg-[#08090B]/75 p-2.5">
                          <div className="flex items-center justify-between gap-2">
                            <span className="flex items-center gap-1.5 text-[11px] font-medium text-[#F4F6FB]">
                              <span
                                className="h-2 w-2 rounded-full"
                                style={{ backgroundColor: statusColor }}
                              />
                              {statusLabel}
                            </span>
                            <span className="font-mono-tabular text-[11px] text-[#7CE4FF]">
                              {isAutoPaused ? '0% GPU' : activeScene.decoderState}
                            </span>
                          </div>

                          <div className="font-mono-tabular mt-1 flex items-center justify-between text-[10px] text-[#7C8596]">
                            <span>Closed UI</span>
                            <span className="text-[#34D399]">0 MB on close</span>
                          </div>

                          <div className="mt-2.5 flex items-center gap-1.5">
                            <button
                              type="button"
                              onClick={() => setIsPlaying((p) => !p)}
                              aria-label={isPlaying ? 'Pause playback' : 'Resume playback'}
                              className="inline-flex min-h-[36px] flex-1 items-center justify-center gap-1.5 rounded-lg border border-white/10 bg-white/[0.06] px-2.5 text-[11px] font-medium text-[#F4F6FB] transition-colors duration-150 hover:bg-white/[0.12] motion-safe:active:scale-[0.97]"
                            >
                              {isPlaying ? (
                                <>
                                  <Pause className="h-3 w-3" />
                                  <span>Pause</span>
                                </>
                              ) : (
                                <>
                                  <Play className="h-3 w-3 text-[#34D399]" />
                                  <span>Play</span>
                                </>
                              )}
                            </button>

                            <button
                              type="button"
                              onClick={() => setIsMuted((m) => !m)}
                              aria-label={isMuted ? 'Unmute wallpaper audio' : 'Mute wallpaper audio'}
                              className="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-white/10 bg-white/[0.06] text-[#9EA6B5] transition-colors duration-150 hover:bg-white/[0.12] hover:text-[#F4F6FB] motion-safe:active:scale-[0.97]"
                            >
                              {isMuted ? (
                                <VolumeX className="h-3.5 w-3.5" />
                              ) : (
                                <Volume2 className="h-3.5 w-3.5 text-[#7CE4FF]" />
                              )}
                            </button>
                          </div>
                        </div>
                      </aside>

                      {/* Right Stage Panel */}
                      <div
                        role="tabpanel"
                        id="hero-tabpanel"
                        aria-labelledby={`hero-tab-${activeTab}`}
                        tabIndex={0}
                        className="glass-stage min-h-[340px] p-4 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[#7CE4FF]/50 sm:p-5"
                      >
                        {activeTab === 'library' && (
                          <div>
                            <div className="flex items-center justify-between gap-2">
                              <div>
                                <h2 className="text-sm font-semibold text-[#F4F6FB]">
                                  Video Library
                                </h2>
                                <p className="text-[11px] text-[#7C8596]">
                                  Click any scene to swap preview output live
                                </p>
                              </div>
                              <button
                                type="button"
                                onClick={handleAddVideoDemo}
                                className="inline-flex min-h-[36px] items-center gap-1.5 rounded-full bg-[#EAEFF6] px-3 py-1 text-[11px] font-semibold text-[#08090B] transition-colors duration-150 hover:bg-white motion-safe:active:scale-[0.97]"
                              >
                                <Plus className="h-3.5 w-3.5 stroke-[2.4]" />
                                <span>Add Video</span>
                              </button>
                            </div>

                            <div className="mt-4 grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                              {WALLPAPER_SCENES.map((scene) => {
                                const selected = scene.id === activeSceneId;
                                return (
                                  <button
                                    key={scene.id}
                                    type="button"
                                    onClick={() => setActiveSceneId(scene.id)}
                                    className={`group overflow-hidden rounded-xl border text-left transition-colors duration-150 motion-safe:active:scale-[0.98] ${
                                      selected
                                        ? 'border-[#58B8FF] bg-[#141A24] ring-1 ring-[#58B8FF]/60'
                                        : 'border-white/[0.08] bg-[#0D1016]/80 hover:border-white/20'
                                    }`}
                                  >
                                    <div
                                      className="relative h-20 w-full overflow-hidden border-b border-white/[0.06]"
                                      style={{ background: scene.previewGradient }}
                                    >
                                      <div
                                        className="absolute inset-0 opacity-75"
                                        style={{
                                          background: `radial-gradient(circle at 72% 38%, ${scene.accent}33 0%, transparent 65%)`,
                                        }}
                                      />
                                      {selected && (
                                        <span className="font-mono-tabular absolute left-2 top-2 inline-flex items-center gap-1 rounded-full border border-[#7CE4FF]/35 bg-[#08090B]/70 px-2 py-0.5 text-[10px] font-medium text-[#7CE4FF] backdrop-blur-md">
                                          <span>●</span> Active
                                        </span>
                                      )}
                                      <span className="font-mono-tabular absolute bottom-1.5 right-2 rounded bg-[#08090B]/65 px-1.5 py-0.5 text-[10px] text-[#9EA6B5]">
                                        {scene.codec}
                                      </span>
                                    </div>
                                    <div className="p-2.5">
                                      <div className="truncate text-xs font-medium text-[#F4F6FB]">
                                        {scene.filename}
                                      </div>
                                      <div className="font-mono-tabular mt-0.5 flex items-center justify-between text-[10px] text-[#7C8596]">
                                        <span>{scene.resolution}</span>
                                        <span>{scene.decoderState}</span>
                                      </div>
                                    </div>
                                  </button>
                                );
                              })}
                            </div>
                          </div>
                        )}

                        {activeTab === 'display' && (
                          <div className="space-y-4">
                            <div>
                              <h2 className="text-sm font-semibold text-[#F4F6FB]">
                                Display &amp; Audio
                              </h2>
                              <p className="text-[11px] text-[#7C8596]">
                                Changes update the live desktop canvas immediately
                              </p>
                            </div>

                            <div className="flex h-[44px] items-center gap-3 rounded-full border border-white/[0.1] bg-[#0A0C10]/80 px-3.5">
                              <button
                                type="button"
                                onClick={() => setIsMuted((m) => !m)}
                                aria-label={isMuted ? 'Unmute audio' : 'Mute audio'}
                                className="inline-flex h-7 items-center gap-1.5 rounded-full bg-white/[0.07] px-2.5 text-[11px] font-medium text-[#F4F6FB] hover:bg-white/[0.13]"
                              >
                                {isMuted ? (
                                  <VolumeX className="h-3.5 w-3.5 text-[#9EA6B5]" />
                                ) : (
                                  <Volume2 className="h-3.5 w-3.5 text-[#7CE4FF]" />
                                )}
                                <span>{isMuted ? 'Muted' : 'Audio'}</span>
                              </button>
                              <input
                                type="range"
                                min={0}
                                max={100}
                                value={isMuted ? 0 : volume}
                                aria-label="Wallpaper audio volume"
                                onChange={(e) => {
                                  const next = Number(e.target.value);
                                  setVolume(next);
                                  if (next > 0 && isMuted) setIsMuted(false);
                                  if (next === 0) setIsMuted(true);
                                }}
                                className="wall-range flex-1"
                              />
                              <span className="font-mono-tabular w-9 text-right text-[11px] text-[#9EA6B5]">
                                {isMuted ? '0%' : `${volume}%`}
                              </span>
                            </div>

                            <div>
                              <span className="text-[11px] font-medium uppercase tracking-wider text-[#7C8596]">
                                Fit Mode
                              </span>
                              <div
                                role="group"
                                aria-label="Preview fit mode"
                                className="mt-2 grid grid-cols-3 gap-2"
                              >
                                {(['fill', 'fit', 'stretch'] as const).map((mode) => {
                                  const selected = fitMode === mode;
                                  return (
                                    <button
                                      key={mode}
                                      type="button"
                                      aria-pressed={selected}
                                      onClick={() => setFitMode(mode)}
                                      className={`flex flex-col items-center gap-2 rounded-xl border p-2.5 text-center transition-colors duration-150 motion-safe:active:scale-[0.97] ${
                                        selected
                                          ? 'border-[#58B8FF] bg-[#141A24] text-[#F4F6FB]'
                                          : 'border-white/[0.08] bg-[#0D1016]/70 text-[#9EA6B5] hover:border-white/20'
                                      }`}
                                    >
                                      <svg
                                        viewBox="0 0 64 34"
                                        className="h-8 w-full max-w-[64px]"
                                        aria-hidden="true"
                                      >
                                        <rect
                                          x="2"
                                          y="2"
                                          width="60"
                                          height="30"
                                          rx="4"
                                          fill="#07090D"
                                          stroke={selected ? '#7CE4FF' : 'rgba(255,255,255,0.2)'}
                                          strokeWidth="1.4"
                                        />
                                        {mode === 'fill' && (
                                          <rect
                                            x="4"
                                            y="4"
                                            width="56"
                                            height="26"
                                            rx="2"
                                            fill="rgba(124,228,255,0.25)"
                                          />
                                        )}
                                        {mode === 'fit' && (
                                          <rect
                                            x="11"
                                            y="4"
                                            width="42"
                                            height="26"
                                            rx="2"
                                            fill="rgba(124,228,255,0.28)"
                                          />
                                        )}
                                        {mode === 'stretch' && (
                                          <>
                                            <rect
                                              x="4"
                                              y="4"
                                              width="56"
                                              height="26"
                                              rx="2"
                                              fill="rgba(88,184,255,0.22)"
                                            />
                                            <path
                                              d="M12 17 L52 17 M47 13 L52 17 L47 21 M17 13 L12 17 L17 21"
                                              stroke="#7CE4FF"
                                              strokeWidth="1.4"
                                              fill="none"
                                            />
                                          </>
                                        )}
                                      </svg>
                                      <span className="text-xs font-medium capitalize">{mode}</span>
                                    </button>
                                  );
                                })}
                              </div>
                            </div>

                            <div>
                              <span className="text-[11px] font-medium uppercase tracking-wider text-[#7C8596]">
                                Target Display
                              </span>
                              <div
                                role="group"
                                aria-label="Target monitor"
                                className="mt-2 grid grid-cols-3 gap-1 rounded-full border border-white/[0.08] bg-[#0A0C10] p-1"
                              >
                                {(
                                  [
                                    { id: 'all', label: 'All Monitors' },
                                    { id: 'primary', label: 'Primary Only' },
                                    { id: 'display2', label: 'Display 2' },
                                  ] as const
                                ).map((opt) => {
                                  const selected = monitorTarget === opt.id;
                                  return (
                                    <button
                                      key={opt.id}
                                      type="button"
                                      aria-pressed={selected}
                                      onClick={() => setMonitorTarget(opt.id)}
                                      className={`min-h-[34px] rounded-full px-2 text-[11px] font-medium transition-colors duration-150 ${
                                        selected
                                          ? 'bg-[#EAEFF6] text-[#08090B]'
                                          : 'text-[#9EA6B5] hover:text-[#F4F6FB]'
                                      }`}
                                    >
                                      {opt.label}
                                    </button>
                                  );
                                })}
                              </div>
                            </div>
                          </div>
                        )}

                        {activeTab === 'performance' && (
                          <div className="space-y-4">
                            <div>
                              <h2 className="text-sm font-semibold text-[#F4F6FB]">
                                PowerGuard &amp; Engine State
                              </h2>
                              <p className="text-[11px] text-[#7C8596]">
                                4×4 WindowFromPoint occlusion + GetSystemPowerStatus &amp; WTS session guards
                              </p>
                            </div>

                            <div className="grid grid-cols-3 gap-2">
                              <div className="rounded-xl border border-white/[0.08] bg-[#0A0C10]/85 p-3">
                                <span className="text-[10px] font-medium uppercase tracking-wider text-[#7C8596]">
                                  CLOSED UI
                                </span>
                                <p className="font-mono-tabular mt-1 text-sm font-semibold text-[#34D399]">
                                  0 MB on close
                                </p>
                              </div>
                              <div className="rounded-xl border border-white/[0.08] bg-[#0A0C10]/85 p-3">
                                <span className="text-[10px] font-medium uppercase tracking-wider text-[#7C8596]">
                                  DECODER
                                </span>
                                <p className="font-mono-tabular mt-1 text-sm font-semibold text-[#7CE4FF]">
                                  {activeScene.codec}
                                </p>
                              </div>
                              <div className="rounded-xl border border-white/[0.08] bg-[#0A0C10]/85 p-3">
                                <span className="text-[10px] font-medium uppercase tracking-wider text-[#7C8596]">
                                  PLAYBACK
                                </span>
                                <p
                                  className="font-mono-tabular mt-1 text-sm font-semibold"
                                  style={{ color: statusColor }}
                                >
                                  {statusLabel}
                                </p>
                              </div>
                            </div>

                            <div className="divide-y divide-white/[0.07] rounded-xl border border-white/[0.08] bg-[#0A0C10]/70 px-3.5">
                              {[
                                {
                                  label: 'Pause on Maximized App',
                                  checked: pauseOnMaximized,
                                  toggle: () => setPauseOnMaximized((v) => !v),
                                },
                                {
                                  label: 'Pause on Fullscreen / Game',
                                  checked: pauseOnGame,
                                  toggle: () => setPauseOnGame((v) => !v),
                                },
                                {
                                  label: 'Pause on Battery Power',
                                  checked: pauseOnBattery,
                                  toggle: () => setPauseOnBattery((v) => !v),
                                },
                                {
                                  label: 'Pause on Session Lock (WTS)',
                                  checked: pauseOnSessionLock,
                                  toggle: () => setPauseOnSessionLock((v) => !v),
                                },
                              ].map((row) => (
                                <div
                                  key={row.label}
                                  className="flex min-h-[42px] items-center justify-between gap-3 py-1.5"
                                >
                                  <span className="text-xs text-[#F4F6FB]">{row.label}</span>
                                  <button
                                    type="button"
                                    role="switch"
                                    aria-checked={row.checked}
                                    aria-label={row.label}
                                    onClick={row.toggle}
                                    className={`relative inline-flex h-6 w-11 shrink-0 items-center rounded-full p-0.5 transition-colors duration-150 ${
                                      row.checked ? 'bg-[#EAEFF6]' : 'bg-white/15'
                                    }`}
                                  >
                                    <span
                                      className={`h-5 w-5 rounded-full bg-[#08090B] shadow motion-safe:transition-transform motion-safe:duration-150 motion-safe:ease-[cubic-bezier(0.23,1,0.32,1)] ${
                                        row.checked ? 'translate-x-5' : 'translate-x-0'
                                      }`}
                                    />
                                  </button>
                                </div>
                              ))}
                            </div>

                            <p className="font-mono-tabular text-[11px] leading-relaxed text-[#7C8596]">
                              Closing this window drops DComp swapchains + D2D bitmaps and calls{' '}
                              <span className="text-[#7CE4FF]">IDXGIDevice3::Trim()</span> → 0 MB UI RAM.
                            </p>
                          </div>
                        )}

                        {activeTab === 'general' && (
                          <div className="space-y-4">
                            <div className="flex items-center justify-between gap-3 rounded-xl border border-white/[0.08] bg-[#0A0C10]/75 p-3">
                              <div className="flex items-center gap-3">
                                <img
                                  src="/brand/chalzwall-logo.png"
                                  alt=""
                                  width={36}
                                  height={36}
                                  className="h-9 w-9 shrink-0 object-contain"
                                />
                                <div>
                                  <div className="text-xs font-semibold text-[#F4F6FB]">
                                    ChalzWall {BINARY_STATS.version}
                                  </div>
                                  <div className="font-mono-tabular text-[10px] text-[#7C8596]">
                                    672 KB · Pure Rust · GPL-3.0-only
                                  </div>
                                </div>
                              </div>
                              <button
                                type="button"
                                onClick={() =>
                                  setConfigNotice((prev) =>
                                    prev ? null : '%LOCALAPPDATA%\\ChalzWall\\config.json'
                                  )
                                }
                                className="rounded-full border border-white/15 bg-white/[0.06] px-3 py-1 text-[11px] font-medium text-[#F4F6FB] hover:bg-white/[0.12]"
                              >
                                Open
                              </button>
                            </div>

                            {configNotice && (
                              <div className="font-mono-tabular rounded-lg border border-[#7CE4FF]/25 bg-[#7CE4FF]/10 px-3 py-2 text-[11px] text-[#7CE4FF]">
                                ShellExecuteW → {configNotice}
                              </div>
                            )}

                            <div className="divide-y divide-white/[0.07] rounded-xl border border-white/[0.08] bg-[#0A0C10]/70 px-3.5">
                              {[
                                {
                                  label: 'Launch at Windows Startup',
                                  checked: launchStartup,
                                  toggle: () => setLaunchStartup((v) => !v),
                                },
                                {
                                  label: 'Mute Audio by Default',
                                  checked: muteDefault,
                                  toggle: () => setMuteDefault((v) => !v),
                                },
                              ].map((row) => (
                                <div
                                  key={row.label}
                                  className="flex min-h-[44px] items-center justify-between gap-3 py-2"
                                >
                                  <span className="text-xs text-[#F4F6FB]">{row.label}</span>
                                  <button
                                    type="button"
                                    role="switch"
                                    aria-checked={row.checked}
                                    aria-label={row.label}
                                    onClick={row.toggle}
                                    className={`relative inline-flex h-6 w-11 shrink-0 items-center rounded-full p-0.5 transition-colors duration-150 ${
                                      row.checked ? 'bg-[#EAEFF6]' : 'bg-white/15'
                                    }`}
                                  >
                                    <span
                                      className={`h-5 w-5 rounded-full bg-[#08090B] shadow motion-safe:transition-transform motion-safe:duration-150 motion-safe:ease-[cubic-bezier(0.23,1,0.32,1)] ${
                                        row.checked ? 'translate-x-5' : 'translate-x-0'
                                      }`}
                                    />
                                  </button>
                                </div>
                              ))}
                            </div>

                            <div className="flex items-center justify-between pt-1">
                              <span className="text-[11px] text-[#7C8596]">
                                Test lazy UI swapchain teardown
                              </span>
                              <button
                                type="button"
                                onClick={() => setWindowOpen(false)}
                                className="rounded-full border border-[#F87171]/35 bg-[#F87171]/12 px-3.5 py-1.5 text-[11px] font-medium text-[#F87171] transition-colors duration-150 hover:bg-[#F87171]/20 motion-safe:active:scale-[0.97]"
                              >
                                Quit ChalzWall
                              </button>
                            </div>
                          </div>
                        )}
                      </div>
                    </div>
                  </motion.div>
                ) : (
                  <motion.div
                    key="closed-ui-hud"
                    initial={reduceMotion ? { opacity: 0 } : { opacity: 0, scale: 0.96 }}
                    animate={reduceMotion ? { opacity: 1 } : { opacity: 1, scale: 1 }}
                    exit={reduceMotion ? { opacity: 0 } : { opacity: 0, scale: 0.96 }}
                    transition={UI_FAST}
                    className="smoked-panel flex max-w-md flex-col items-center rounded-2xl p-6 text-center"
                  >
                    <span className="font-mono-tabular inline-flex items-center gap-1.5 rounded-full border border-[#34D399]/35 bg-[#34D399]/10 px-3 py-1 text-[11px] font-medium text-[#34D399]">
                      ● Wallpaper Running Behind Icons
                    </span>
                    <p className="font-mono-tabular mt-3 text-xs leading-relaxed text-[#F4F6FB]">
                      UI Closed · DComp Swapchain Destroyed · IDXGIDevice3::Trim() → 0 MB UI RAM
                    </p>
                    <button
                      type="button"
                      onClick={() => setWindowOpen(true)}
                      className="mt-4 inline-flex min-h-[40px] items-center gap-2 rounded-full bg-[#EAEFF6] px-5 py-2 text-xs font-semibold text-[#08090B] transition-colors duration-150 hover:bg-white motion-safe:active:scale-[0.97]"
                    >
                      <img
                        src="/brand/chalzwall-logo.png"
                        alt=""
                        width={16}
                        height={16}
                        className="h-4 w-4 object-contain"
                      />
                      <span>Reopen ChalzWall</span>
                    </button>
                  </motion.div>
                )}
              </AnimatePresence>
            </div>

            {/* Bottom 40px Smoked Windows Taskbar Strip */}
            <div className="absolute inset-x-0 bottom-0 z-[6] flex min-h-[40px] flex-wrap items-center justify-between gap-2 border-t border-white/[0.1] bg-[#090B0F]/88 px-3 py-1.5 backdrop-blur-xl">
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={() => setSimulateGame((g) => !g)}
                  aria-pressed={simulateGame}
                  className={`inline-flex min-h-[28px] items-center gap-1.5 rounded-full border px-2.5 text-[11px] font-medium transition-colors duration-150 ${
                    simulateGame
                      ? 'border-[#FBBF24]/50 bg-[#FBBF24]/15 text-[#FBBF24]'
                      : 'border-white/10 bg-white/[0.04] text-[#9EA6B5] hover:border-white/25 hover:text-[#F4F6FB]'
                  }`}
                >
                  <Gamepad2 className="h-3.5 w-3.5" />
                  <span>Simulate Fullscreen Game</span>
                </button>

                <button
                  type="button"
                  onClick={() => setIsPlaying((p) => !p)}
                  aria-pressed={!isPlaying}
                  className="inline-flex min-h-[28px] items-center gap-1.5 rounded-full border border-white/10 bg-white/[0.04] px-2.5 text-[11px] font-medium text-[#9EA6B5] transition-colors duration-150 hover:border-white/25 hover:text-[#F4F6FB]"
                >
                  {isPlaying ? (
                    <>
                      <Pause className="h-3 w-3" />
                      <span>Pause Wallpaper</span>
                    </>
                  ) : (
                    <>
                      <Play className="h-3 w-3 text-[#34D399]" />
                      <span>Resume Wallpaper</span>
                    </>
                  )}
                </button>

                <span className="font-mono-tabular hidden text-[11px] text-[#7C8596] sm:inline">
                  Fit: <span className="capitalize text-[#9EA6B5]">{fitMode}</span>
                </span>
              </div>

              <div className="ml-auto flex items-center gap-2.5">
                <button
                  type="button"
                  onClick={() => setWindowOpen((open) => !open)}
                  aria-label={windowOpen ? 'Minimize ChalzWall tray window' : 'Reopen ChalzWall window'}
                  title={windowOpen ? 'ChalzWall Running (Click to toggle UI)' : 'Reopen ChalzWall UI'}
                  className="inline-flex h-7 w-7 items-center justify-center rounded-md border border-white/10 bg-white/[0.06] transition-colors duration-150 hover:border-[#7CE4FF]/50 hover:bg-white/[0.12]"
                >
                  <img
                    src="/brand/chalzwall-logo.png"
                    alt=""
                    width={18}
                    height={18}
                    className="h-[18px] w-[18px] object-contain"
                  />
                </button>
                <span className="font-mono-tabular text-[11px] text-[#9EA6B5]">03:24 AM</span>
              </div>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
