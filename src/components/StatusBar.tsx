import { MicOff, Volume2 } from "lucide-react";
import type { Hotkey } from "../types";

interface StatusBarProps {
  levelDb: number | null;
  sampleRate: number;
  channels: number;
  clipping: boolean;
  muted: boolean;
  hotkey: Hotkey;
}

export function StatusBar({
  levelDb,
  sampleRate,
  channels,
  clipping,
  muted,
  hotkey,
}: StatusBarProps) {
  const levelLabel =
    levelDb !== null && Number.isFinite(levelDb)
      ? `${levelDb.toFixed(1)} dB`
      : "−∞ dB";
  const rateLabel =
    sampleRate % 1000 === 0 ? `${sampleRate / 1000} kHz` : `${sampleRate} Hz`;

  return (
    <footer
      aria-label="Status audio"
      className="flex h-9 shrink-0 items-center justify-between gap-3 border-t border-white/10 bg-card px-4 text-xs text-slate-400"
    >
      <div className="flex min-w-0 items-center gap-4">
        <span className="inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap">
          <Volume2 size={14} aria-hidden="true" className="text-slate-500" />
          <span
            className={`tabular-nums ${
              clipping ? "text-red-300" : "text-slate-300"
            }`}
          >
            {levelLabel}
          </span>
          {clipping ? (
            <span className="rounded bg-red-400/15 px-1 text-[11px] text-red-300">
              Clip
            </span>
          ) : null}
        </span>
        <span className="truncate whitespace-nowrap">
          {rateLabel} · {channels} ch
        </span>
      </div>

      <div className="flex shrink-0 items-center gap-2 whitespace-nowrap">
        <span className="hidden items-center gap-1 sm:inline-flex">
          {hotkey.keys.map((key) => (
            <kbd
              key={key}
              className="rounded border border-white/10 bg-[#11141a] px-1.5 py-0.5 font-sans text-[11px] text-slate-300"
            >
              {key}
            </kbd>
          ))}
        </span>
        <span
          className={`inline-flex items-center gap-1 ${
            muted ? "text-amber-300" : "text-slate-400"
          }`}
        >
          <MicOff size={13} aria-hidden="true" />
          {muted ? "Mute aktif" : "Mute"}
        </span>
      </div>
    </footer>
  );
}
