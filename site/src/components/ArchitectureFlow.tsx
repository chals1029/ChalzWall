import { useRef, useState, type CSSProperties } from 'react';
import { motion, useInView, useReducedMotion } from 'motion/react';
import { ARCH_SCHEMATIC_NODES, WINDOWS_RELEASE, type ArchNodeId } from '../data/wallData';
import {
  EASE_OUT_STRONG,
  REDUCED_INSTANT,
  SPRING_MASCOT,
  SPRING_NODE,
} from '../lib/motionTokens';
import { BorderBeam } from './MotionPrimitives';

interface SvgNodePlacement<T extends string> {
  id: T;
  x: number;
  y: number;
  w: number;
  h: number;
  sub: string;
}

const WALL_SVG_NODES: SvgNodePlacement<ArchNodeId>[] = [
  { id: 'root', x: 18, y: 118, w: 154, h: 68, sub: `${WINDOWS_RELEASE.sizeLabel} Single EXE` },
  { id: 'host', x: 236, y: 26, w: 278, h: 64, sub: 'Win11 24H2+ & Win10 WorkerW' },
  { id: 'dxva', x: 578, y: 26, w: 284, h: 64, sub: 'Zero-Copy GPU · 1×1 Dimmer' },
  { id: 'guard', x: 236, y: 120, w: 278, h: 64, sub: '~400 ms · WTS Lock · Battery' },
  { id: 'ui', x: 578, y: 120, w: 284, h: 64, sub: 'IDXGIDevice3::Trim() · 0%-Idle STA' },
  {
    id: 'updater',
    x: 236,
    y: 218,
    w: 626,
    h: 64,
    sub: 'SHA256SUMS.txt · Atomic Swap · Rollback · Ctrl+Shift+Alt+P / N',
  },
];

interface CircuitConduit {
  id: string;
  from: ArchNodeId;
  to: ArchNodeId;
  d: string;
  ports: [[number, number], [number, number]];
  dashed?: boolean;
  mainBus?: boolean;
}

const CIRCUIT_CONDUITS: CircuitConduit[] = [
  {
    id: 'root-host',
    from: 'root',
    to: 'host',
    d: 'M 172 136 L 196 136 Q 204 136 204 128 L 204 66 Q 204 58 212 58 L 236 58',
    ports: [
      [172, 136],
      [236, 58],
    ],
    mainBus: true,
  },
  {
    id: 'host-dxva',
    from: 'host',
    to: 'dxva',
    d: 'M 514 58 L 578 58',
    ports: [
      [514, 58],
      [578, 58],
    ],
    mainBus: true,
  },
  {
    id: 'root-guard',
    from: 'root',
    to: 'guard',
    d: 'M 172 152 L 236 152',
    ports: [
      [172, 152],
      [236, 152],
    ],
    mainBus: true,
  },
  {
    id: 'guard-dxva',
    from: 'guard',
    to: 'dxva',
    d: 'M 375 120 L 375 111 Q 375 105 381 105 L 714 105 Q 720 105 720 99 L 720 90',
    ports: [
      [375, 120],
      [720, 90],
    ],
    dashed: true,
  },
  {
    id: 'guard-ui',
    from: 'guard',
    to: 'ui',
    d: 'M 514 152 L 578 152',
    ports: [
      [514, 152],
      [578, 152],
    ],
  },
  {
    id: 'root-updater',
    from: 'root',
    to: 'updater',
    d: 'M 172 168 L 196 168 Q 204 168 204 176 L 204 242 Q 204 250 212 250 L 236 250',
    ports: [
      [172, 168],
      [236, 250],
    ],
    dashed: true,
  },
  {
    id: 'updater-guard',
    from: 'updater',
    to: 'guard',
    d: 'M 375 218 L 375 184',
    ports: [
      [375, 218],
      [375, 184],
    ],
  },
  {
    id: 'updater-ui',
    from: 'updater',
    to: 'ui',
    d: 'M 720 218 L 720 184',
    ports: [
      [720, 218],
      [720, 184],
    ],
  },
];

const CIRCUIT_STREAKS = [
  {
    id: 'streak-video-bus',
    d: 'M 172 136 L 196 136 Q 204 136 204 128 L 204 66 Q 204 58 212 58 L 578 58',
    dur: '2.9s',
    delay: '0s',
  },
  {
    id: 'streak-guard-bus',
    d: 'M 172 152 L 578 152',
    dur: '3.1s',
    delay: '0.8s',
  },
  {
    id: 'streak-pause-signal',
    d: 'M 375 120 L 375 111 Q 375 105 381 105 L 714 105 Q 720 105 720 99 L 720 90',
    dur: '3.6s',
    delay: '1.4s',
  },
  {
    id: 'streak-updater-bus',
    d: 'M 172 168 L 196 168 Q 204 168 204 176 L 204 242 Q 204 250 212 250 L 236 250',
    dur: '3.8s',
    delay: '2.0s',
  },
  {
    id: 'streak-updater-ui',
    d: 'M 720 218 L 720 184',
    dur: '2.5s',
    delay: '1.1s',
  },
] as const;

const NODE_DELAYS = [0, 0.04, 0.075, 0.11, 0.14, 0.17] as const;

export function ArchitectureFlow() {
  const [selectedId, setSelectedId] = useState<ArchNodeId>('dxva');
  const reduceMotion = useReducedMotion() ?? false;
  const schematicRef = useRef<HTMLDivElement | null>(null);
  const schematicInView = useInView(schematicRef, { once: true, amount: 0.2 });

  const activeNode =
    ARCH_SCHEMATIC_NODES.find((node) => node.id === selectedId) ?? ARCH_SCHEMATIC_NODES[0];

  const isConduitActive = (conduit: CircuitConduit) =>
    selectedId === conduit.from ||
    selectedId === conduit.to ||
    (selectedId === 'root' && Boolean(conduit.mainBus));

  return (
    <section
      id="architecture"
      className="scroll-mt-16 border-t border-[var(--rim-hairline)] py-20 sm:py-24"
    >
      <div className="mx-auto max-w-6xl px-4 sm:px-6">
        {/* Header */}
        <div className="mb-10 flex items-start gap-4">
          <motion.img
            src="/brand/chalzwall-icon-settings.png"
            alt="ChalzWall Engine Architecture emblem"
            width={48}
            height={48}
            whileHover={reduceMotion ? undefined : { rotate: -6, scale: 1.05 }}
            transition={SPRING_MASCOT}
            className="mt-0.5 h-12 w-12 shrink-0 rounded-[13px] shadow-[var(--shadow-emblem)]"
          />
          <div>
            <p className="font-mono-tabular text-[11px] font-medium uppercase tracking-[0.14em] text-[var(--ink-muted)]">
              Process &amp; Pipeline Topology
            </p>
            <h2 className="mt-1.5 text-2xl font-bold tracking-[-0.03em] text-[var(--ink-primary)] sm:text-4xl">
              Direct to the Windows GPU.
            </h2>
            <p className="mt-1.5 text-sm text-[var(--ink-muted)]">
              Select any node to inspect its pure-Rust module and Win32 primitive.
            </p>
          </div>
        </div>

        {/* Desktop Visual Circuit Schematic with Rounded-Elbow Traces & GPU offset-path Streaks */}
        <div
          ref={schematicRef}
          className="studio-stage relative hidden w-full overflow-hidden rounded-[20px] px-4 py-5 md:block"
        >
          <BorderBeam duration={9.5} />

          <svg
            viewBox="0 0 880 306"
            className="relative z-10 h-auto w-full select-none"
            aria-hidden="true"
          >
            <defs>
              <linearGradient
                id="wall-circuit-streak-grad"
                gradientUnits="userSpaceOnUse"
                x1="-16"
                y1="0"
                x2="2"
                y2="0"
              >
                <stop offset="0%" style={{ stopColor: 'var(--svg-streak-0)' }} />
                <stop offset="70%" style={{ stopColor: 'var(--svg-streak-70)' }} />
                <stop offset="100%" style={{ stopColor: 'var(--svg-streak-100)' }} />
              </linearGradient>
            </defs>

            {/* Rounded-elbow circuit conduits with active endpoint lighting */}
            {CIRCUIT_CONDUITS.map((conduit) => {
              const active = isConduitActive(conduit);
              return (
                <path
                  key={conduit.id}
                  d={conduit.d}
                  fill="none"
                  stroke={active ? 'var(--svg-conduit-active)' : 'var(--svg-conduit)'}
                  strokeWidth={active ? 1.6 : conduit.mainBus ? 1.4 : 1.25}
                  strokeDasharray={conduit.dashed && !active ? '4 4' : undefined}
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  className="transition-[stroke] duration-200"
                />
              );
            })}

            {/* Exact-path GPU offset-path hairline streaks */}
            {!reduceMotion &&
              CIRCUIT_STREAKS.map((streak) => (
                <g
                  key={streak.id}
                  className="circuit-streak"
                  style={
                    {
                      offsetPath: `path("${streak.d}")`,
                      ['--streak-dur' as string]: streak.dur,
                      ['--streak-delay' as string]: streak.delay,
                    } as CSSProperties
                  }
                >
                  <rect
                    x="-16"
                    y="-0.85"
                    width="18"
                    height="1.7"
                    rx="0.85"
                    fill="url(#wall-circuit-streak-grad)"
                  />
                </g>
              ))}

            {WALL_SVG_NODES.map((placement, idx) => {
              const meta = ARCH_SCHEMATIC_NODES.find((n) => n.id === placement.id)!;
              const isSelected = selectedId === placement.id;

              return (
                <motion.g
                  key={placement.id}
                  onClick={() => setSelectedId(placement.id)}
                  initial={reduceMotion ? false : { opacity: 0, y: 8 }}
                  animate={
                    schematicInView || reduceMotion ? { opacity: 1, y: 0 } : { opacity: 0, y: 8 }
                  }
                  transition={
                    reduceMotion
                      ? REDUCED_INSTANT
                      : {
                          duration: 0.38,
                          delay: NODE_DELAYS[idx] ?? 0.17,
                          ease: EASE_OUT_STRONG,
                        }
                  }
                  className="cursor-pointer"
                >
                  <rect
                    x={placement.x}
                    y={placement.y}
                    width={placement.w}
                    height={placement.h}
                    rx={12}
                    fill={isSelected ? 'var(--svg-node-fill-active)' : 'var(--svg-node-fill)'}
                    stroke={
                      isSelected ? 'var(--svg-node-stroke-active)' : 'var(--svg-node-stroke)'
                    }
                    strokeWidth={isSelected ? 1.5 : 1}
                  />
                  {isSelected && (
                    <motion.rect
                      layoutId="arch-active-ring-wall"
                      x={placement.x - 3}
                      y={placement.y - 3}
                      width={placement.w + 6}
                      height={placement.h + 6}
                      rx={14}
                      fill="none"
                      stroke="var(--svg-ring-active)"
                      strokeWidth="1.25"
                      transition={reduceMotion ? REDUCED_INSTANT : SPRING_NODE}
                    />
                  )}
                  <text
                    x={placement.x + 14}
                    y={placement.y + 25}
                    fill={isSelected ? 'var(--svg-label-active)' : 'var(--svg-label)'}
                    fontSize="12.5"
                    fontWeight="600"
                    fontFamily="Geist, system-ui, sans-serif"
                  >
                    {meta.shortLabel}
                  </text>
                  <text
                    x={placement.x + 14}
                    y={placement.y + 44}
                    fill="var(--svg-sub)"
                    fontSize="10.2"
                    fontFamily="JetBrains Mono, ui-monospace, monospace"
                  >
                    {placement.sub}
                  </text>
                </motion.g>
              );
            })}

            {/* Subtle terminal port dots along node borders */}
            {CIRCUIT_CONDUITS.map((conduit) => {
              const active = isConduitActive(conduit);
              const fill = active ? 'var(--svg-port-active)' : 'var(--svg-port)';
              return (
                <g key={`${conduit.id}-ports`}>
                  <circle
                    cx={conduit.ports[0][0]}
                    cy={conduit.ports[0][1]}
                    r="2"
                    fill={fill}
                    className="transition-[fill] duration-200"
                  />
                  <circle
                    cx={conduit.ports[1][0]}
                    cy={conduit.ports[1][1]}
                    r="2"
                    fill={fill}
                    className="transition-[fill] duration-200"
                  />
                </g>
              );
            })}
          </svg>
        </div>

        {/* Accessible Semantic HTML Node Selector Grid */}
        <div
          role="group"
          aria-label="ChalzWall native architecture modules"
          className="mt-4 grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3"
        >
          {ARCH_SCHEMATIC_NODES.map((node, idx) => {
            const isSelected = selectedId === node.id;
            return (
              <motion.button
                key={node.id}
                type="button"
                aria-pressed={isSelected}
                onClick={() => setSelectedId(node.id)}
                initial={reduceMotion ? false : { opacity: 0, y: 8 }}
                whileInView={{ opacity: 1, y: 0 }}
                viewport={{ once: true, amount: 0.2 }}
                transition={
                  reduceMotion
                    ? REDUCED_INSTANT
                    : {
                        duration: 0.36,
                        delay: NODE_DELAYS[idx] ?? 0.17,
                        ease: EASE_OUT_STRONG,
                      }
                }
                className={`relative flex flex-col items-start rounded-xl border p-3.5 text-left transition-[background-color,border-color,transform] duration-150 ease-[cubic-bezier(0.23,1,0.32,1)] motion-safe:active:scale-[0.98] ${
                  isSelected
                    ? 'border-[var(--rim-active)] bg-[var(--bg-card-active)] shadow-[var(--shadow-glass-btn)]'
                    : 'border-[var(--rim-hairline)] bg-[var(--bg-card-idle)] hover:border-[var(--rim-hover)] hover:bg-[var(--bg-card-hover)]'
                }`}
              >
                {isSelected && (
                  <motion.span
                    layoutId="arch-card-active-wall"
                    transition={reduceMotion ? REDUCED_INSTANT : SPRING_NODE}
                    aria-hidden="true"
                    className="pointer-events-none absolute -inset-px rounded-xl border border-[var(--rim-active)]"
                  />
                )}
                <span className="relative z-10 text-[13px] font-semibold leading-snug text-[var(--ink-primary)]">
                  {node.shortLabel}
                </span>
                <span className="font-mono-tabular relative z-10 mt-1 text-[11px] leading-snug text-[var(--ink-muted)]">
                  {node.badge}
                </span>
              </motion.button>
            );
          })}
        </div>

        {/* Selected Module Inspection Strip */}
        <div className="mt-5 flex flex-col justify-between gap-4 border-t border-[var(--rim-hairline)] pt-5 sm:flex-row sm:items-center">
          <div className="flex items-start gap-3.5 sm:items-center">
            <img
              src={activeNode.mascotSrc}
              alt=""
              width={40}
              height={40}
              className="h-10 w-10 shrink-0 rounded-[11px] border border-[var(--rim-subtle)]"
            />
            <div>
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-sm font-semibold text-[var(--ink-primary)]">
                  {activeNode.title}
                </span>
                <code className="font-mono-tabular rounded bg-[var(--bg-code)] px-2 py-0.5 text-[11px] text-[var(--ink-platinum)]">
                  {activeNode.file}
                </code>
                <span className="font-mono-tabular text-[11px] text-[var(--ink-muted)]">
                  {activeNode.badge}
                </span>
              </div>
              <p className="mt-1 text-xs leading-relaxed text-[var(--ink-muted)]">
                {activeNode.role}
              </p>
            </div>
          </div>
        </div>

        {/* Live Stack Spec Table */}
        <div className="mt-6 overflow-hidden rounded-2xl border border-[var(--rim-hairline)] bg-[var(--bg-surface)]">
          <div className="hidden grid-cols-[1.2fr_1.15fr_1.2fr_1.45fr] border-b border-[var(--rim-hairline)] bg-[var(--bg-surface-subtle)] px-5 py-2.5 text-[10px] font-semibold uppercase tracking-[0.12em] text-[var(--ink-subtle)] md:grid md:gap-4">
            <span>Module</span>
            <span>Source</span>
            <span>Win32 / DXGI Primitive</span>
            <span>Runtime Role</span>
          </div>

          <div className="divide-y divide-[var(--rim-hairline)]">
            {ARCH_SCHEMATIC_NODES.map((node) => {
              const isSelected = selectedId === node.id;
              return (
                <button
                  key={`spec-${node.id}`}
                  type="button"
                  aria-pressed={isSelected}
                  onClick={() => setSelectedId(node.id)}
                  className={`grid w-full grid-cols-1 gap-1.5 px-4 py-3 text-left text-xs transition-colors duration-150 focus-visible:outline-offset-[-2px]! md:grid-cols-[1.2fr_1.15fr_1.2fr_1.45fr] md:items-center md:gap-4 md:px-5 ${
                    isSelected
                      ? 'bg-[var(--bg-card-active)]'
                      : 'hover:bg-[var(--bg-row-hover)]'
                  }`}
                >
                  <span className="flex items-center gap-2 font-semibold text-[var(--ink-primary)]">
                    <span
                      className={`h-1.5 w-1.5 shrink-0 rounded-full ${
                        isSelected
                          ? 'bg-[var(--accent-emerald-dot)]'
                          : 'bg-[var(--ink-subtle)] opacity-50'
                      }`}
                    />
                    {node.shortLabel}
                  </span>
                  <code className="font-mono-tabular text-[11px] text-[var(--ink-platinum)]">
                    {node.file}
                  </code>
                  <span className="font-mono-tabular text-[11px] text-[var(--ink-muted)]">
                    {node.primitive}
                  </span>
                  <span className="text-[11px] text-[var(--ink-muted)]">{node.badge}</span>
                </button>
              );
            })}
          </div>
        </div>
      </div>
    </section>
  );
}
