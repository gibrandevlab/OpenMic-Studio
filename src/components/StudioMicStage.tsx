import { Mic, MicOff } from "lucide-react";
import type { MeterPayload } from "../types";

interface StudioMicStageProps {
  deviceName?: string;
  connected: boolean;
  muted: boolean;
  meter: MeterPayload | null;
  onMutedChange: (muted: boolean) => void;
}

const MIN_DB = -60;
const SEGMENTS = 36;

function dbToNormalized(db: number | null): number {
  if (db === null || !Number.isFinite(db)) {
    return 0;
  }
  return Math.min(1, Math.max(0, (db - MIN_DB) / -MIN_DB));
}

export function StudioMicStage({
  deviceName,
  connected,
  muted,
  meter,
  onMutedChange,
}: StudioMicStageProps) {
  const level = muted ? 0 : dbToNormalized(meter?.peakDb ?? null);
  const holdLevel = muted ? 0 : dbToNormalized(meter?.peakHoldDb ?? null);
  const activeSegments = Math.round(level * SEGMENTS);
  const holdSegment = holdLevel > 0 ? Math.min(SEGMENTS - 1, Math.floor(holdLevel * SEGMENTS)) : -1;
  const clipping = !muted && (meter?.clipping ?? false);

  return (
    <section
      aria-label="Visual mikrofon"
      className="relative hidden w-[360px] shrink-0 flex-col justify-between overflow-hidden px-5 py-4 lg:flex xl:w-[400px]"
    >
      {/* Ambient background glow */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-0"
        style={{
          background: muted
            ? "radial-gradient(circle at 56% 52%, rgba(245, 158, 11, 0.08) 0%, rgba(15, 17, 21, 0) 62%)"
            : "radial-gradient(circle at 56% 52%, rgba(79, 140, 255, 0.14) 0%, rgba(15, 17, 21, 0) 62%)",
        }}
      />

      {/* Device pill badge */}
      <div className="relative z-10 flex items-center gap-2">
        <div className="inline-flex max-w-full items-center gap-2 rounded-xl border border-white/10 bg-[#14171d]/90 px-3 py-2 text-xs shadow-lg backdrop-blur">
          <span className="text-slate-400">Device:</span>
          <span
            aria-hidden="true"
            className={`h-2 w-2 shrink-0 rounded-full ${
              !connected
                ? "bg-amber-400"
                : muted
                  ? "bg-red-400"
                  : "bg-emerald-400"
            }`}
          />
          <span className="truncate font-semibold text-slate-100">
            {deviceName ?? "Tidak ada mikrofon"}
          </span>
        </div>
      </div>

      {/* Main stage: Vertical meter + Studio microphone hero */}
      <div className="relative z-10 flex flex-1 items-center gap-4 py-4">
        {/* Vertical segmented meter + mute button */}
        <div className="flex flex-col items-center gap-3 rounded-2xl border border-white/10 bg-[#14171d]/85 px-2.5 py-4 shadow-xl backdrop-blur">
          <div
            role="meter"
            aria-label="Level mikrofon"
            aria-valuemin={MIN_DB}
            aria-valuemax={0}
            aria-valuenow={muted ? MIN_DB : Math.round(meter?.peakDb ?? MIN_DB)}
            className="flex h-64 w-5 flex-col-reverse justify-between gap-[3px]"
          >
            {Array.from({ length: SEGMENTS }, (_, index) => {
              const isActive = index < activeSegments;
              const isHold = index === holdSegment && holdSegment >= 0;
              const ratio = index / SEGMENTS;
              let colorClass = "bg-white/10";
              if (isActive || isHold) {
                if (ratio > 0.88 || clipping) {
                  colorClass = "bg-red-400 shadow-[0_0_6px_rgba(248,113,113,0.6)]";
                } else if (ratio > 0.68) {
                  colorClass = "bg-amber-300";
                } else {
                  colorClass = "bg-accent shadow-[0_0_6px_rgba(79,140,255,0.45)]";
                }
              }
              return (
                <div
                  key={index}
                  className={`h-[2px] w-full rounded-full transition-colors duration-75 ${colorClass}`}
                />
              );
            })}
          </div>

          <button
            type="button"
            onClick={() => onMutedChange(!muted)}
            aria-label={muted ? "Unmute mikrofon" : "Mute mikrofon"}
            title={muted ? "Unmute mikrofon" : "Mute mikrofon"}
            className={`flex h-9 w-9 items-center justify-center rounded-full border transition-all focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent ${
              muted
                ? "border-red-400/50 bg-red-500/20 text-red-300 shadow-[0_0_16px_rgba(248,113,113,0.25)]"
                : "border-white/15 bg-white/10 text-slate-100 hover:bg-white/15"
            }`}
          >
            {muted ? <MicOff size={16} /> : <Mic size={16} />}
          </button>
        </div>

        {/* Stylized studio microphone hero */}
        <div className="relative flex flex-1 flex-col items-center justify-center">
          {/* Dynamic ring reacting to audio level */}
          <div
            aria-hidden="true"
            className="absolute h-56 w-56 rounded-full border transition-transform duration-100"
            style={{
              borderColor: muted
                ? "rgba(248, 113, 113, 0.2)"
                : `rgba(79, 140, 255, ${0.15 + level * 0.45})`,
              transform: `scale(${0.92 + level * 0.16})`,
            }}
          />

          <svg
            viewBox="0 0 220 300"
            className="relative h-72 w-auto drop-shadow-[0_24px_38px_rgba(0,0,0,0.65)]"
            aria-hidden="true"
          >
            <defs>
              <linearGradient id="micBody" x1="0" y1="0" x2="1" y2="0">
                <stop offset="0%" stopColor="#1b1f27" />
                <stop offset="42%" stopColor="#2f3542" />
                <stop offset="68%" stopColor="#232833" />
                <stop offset="100%" stopColor="#14171d" />
              </linearGradient>
              <linearGradient id="micFoam" x1="0" y1="0" x2="1" y2="0">
                <stop offset="0%" stopColor="#101217" />
                <stop offset="38%" stopColor="#22262e" />
                <stop offset="100%" stopColor="#0c0e12" />
              </linearGradient>
              <linearGradient id="micAccent" x1="0" y1="0" x2="1" y2="0">
                <stop offset="0%" stopColor={muted ? "#f87171" : "#4f8cff"} />
                <stop offset="100%" stopColor={muted ? "#ef4444" : "#38bdf8"} />
              </linearGradient>
            </defs>

            {/* Stand mount */}
            <rect x="98" y="218" width="24" height="36" rx="6" fill="#1b1f27" />
            <path d="M72 254 Q110 246 148 254 L154 270 Q110 264 66 270 Z" fill="#14171d" stroke="#2f3542" strokeWidth="1.5" />

            {/* Shock mount arcs */}
            <path d="M46 138 C46 196 174 196 174 138" fill="none" stroke="#2b303c" strokeWidth="7" strokeLinecap="round" />
            <path d="M58 122 C58 178 162 178 162 122" fill="none" stroke="#1f242e" strokeWidth="4" strokeLinecap="round" />

            {/* Mic lower body */}
            <rect x="74" y="138" width="72" height="92" rx="14" fill="url(#micBody)" stroke="#3a4150" strokeWidth="1.2" />

            {/* Glowing LED ring */}
            <rect
              x="74"
              y="148"
              width="72"
              height="4.5"
              fill="url(#micAccent)"
              opacity={muted ? 0.55 : 0.75 + level * 0.25}
            />

            {/* Gain knob */}
            <circle cx="110" cy="186" r="14" fill="#14171d" stroke={muted ? "#f87171" : "#4f8cff"} strokeWidth="2" opacity={0.85} />
            <circle cx="110" cy="186" r="8" fill="#272c38" />
            <line x1="110" y1="186" x2="110" y2="179" stroke="#e2e8f0" strokeWidth="2" strokeLinecap="round" />

            {/* Foam windscreen head */}
            <rect x="68" y="34" width="84" height="114" rx="40" fill="url(#micFoam)" stroke="#2e3440" strokeWidth="1.2" />
            {/* Subtle grille texture lines */}
            {[56, 70, 84, 98, 112, 126].map((y) => (
              <line
                key={y}
                x1="82"
                y1={y}
                x2="138"
                y2={y}
                stroke="#ffffff"
                strokeOpacity="0.04"
                strokeWidth="1.5"
                strokeLinecap="round"
              />
            ))}
          </svg>

          <p className="mt-2 text-xs font-medium tracking-wide text-slate-400">
            {muted ? "Mikrofon dibungkam" : connected ? "Siap digunakan" : "Menunggu perangkat"}
          </p>
        </div>
      </div>

      {/* Subtle footer caption */}
      <p className="relative z-10 text-[11px] text-slate-500">
        {connected ? "Pemrosesan real-time aktif" : "Sambungkan mikrofon untuk mulai"}
      </p>
    </section>
  );
}
