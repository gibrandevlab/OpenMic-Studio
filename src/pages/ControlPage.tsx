import { useState } from "react";
import {
  AudioLines,
  Gauge,
  Mic,
  MicOff,
  SlidersHorizontal,
  Volume2,
} from "lucide-react";
import { PageHeader } from "../components/PageHeader";
import { Card } from "../components/ui/Card";
import { Slider } from "../components/ui/Slider";
import { Toggle } from "../components/ui/Toggle";
import {
  AUDIO_CHAIN,
  CONTROL_DEFAULTS,
  MOCK_LEVEL_DB,
  MUTE_HOTKEY,
} from "../data/mock";
import { pickSampleRate } from "../lib/audio";
import type { AudioDeviceInfo } from "../types";

interface ControlPageProps {
  device: AudioDeviceInfo | undefined;
  connected: boolean;
  muted: boolean;
  onMutedChange: (muted: boolean) => void;
}

const MIN_DB = -60;

function formatDb(db: number) {
  return Number.isFinite(db) ? `${db.toFixed(1)} dB` : "−∞ dB";
}

function dbToPercent(db: number) {
  if (!Number.isFinite(db)) {
    return 0;
  }
  return Math.min(100, Math.max(0, ((db - MIN_DB) / -MIN_DB) * 100));
}

function formatRate(sampleRate: number) {
  return sampleRate % 1000 === 0
    ? `${sampleRate / 1000} kHz`
    : `${sampleRate} Hz`;
}

function LevelRow({
  label,
  db,
  accent = false,
}: {
  label: string;
  db: number;
  accent?: boolean;
}) {
  const percent = dbToPercent(db);

  return (
    <div className="py-1.5">
      <div className="flex items-center justify-between gap-3 text-xs">
        <span className="text-slate-400">{label}</span>
        <span className="tabular-nums text-slate-200">{formatDb(db)}</span>
      </div>
      <div
        className="mt-1.5 h-2 w-full overflow-hidden rounded-full bg-white/5"
        aria-hidden="true"
      >
        <div
          className={`h-full rounded-full transition-[width] duration-200 ${
            accent ? "bg-accent" : "bg-slate-500"
          }`}
          style={{ width: `${percent}%` }}
        />
      </div>
    </div>
  );
}

export function ControlPage({
  device,
  connected,
  muted,
  onMutedChange,
}: ControlPageProps) {
  const [gainDb, setGainDb] = useState(CONTROL_DEFAULTS.gainDb);
  const [monitorDb, setMonitorDb] = useState(CONTROL_DEFAULTS.monitorDb);

  const processedDb = muted ? Number.NEGATIVE_INFINITY : MOCK_LEVEL_DB.processed;

  return (
    <div>
      <PageHeader
        title="Control"
        description="Atur input, gain, dan monitor mikrofon."
      />

      <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,260px),1fr))] gap-4">
        <Card title="Mikrofon aktif" icon={<Mic size={16} />}>
          {device ? (
            <>
              <p className="text-sm font-medium text-slate-100">
                {device.name}
              </p>
              <p className="mt-0.5 text-xs text-slate-400">
                {device.isDefault ? "Perangkat default sistem" : "Perangkat input"}
              </p>
              <dl className="mt-3 space-y-1.5 text-xs">
                <div className="flex items-center justify-between gap-3">
                  <dt className="text-slate-400">Sample rate</dt>
                  <dd className="tabular-nums text-slate-200">
                    {formatRate(pickSampleRate(device.sampleRates))}
                  </dd>
                </div>
                <div className="flex items-center justify-between gap-3">
                  <dt className="text-slate-400">Channel</dt>
                  <dd className="tabular-nums text-slate-200">
                    {device.channels} ch
                  </dd>
                </div>
                <div className="flex items-center justify-between gap-3">
                  <dt className="text-slate-400">Status</dt>
                  <dd
                    className={
                      connected ? "text-emerald-300" : "text-amber-300"
                    }
                  >
                    {connected ? "Tersedia" : "Disconnected"}
                  </dd>
                </div>
              </dl>
            </>
          ) : (
            <p className="text-sm text-slate-400">
              {connected
                ? "Tidak ada mikrofon terdeteksi."
                : "Mikrofon terputus. Perangkat akan tersambung lagi saat muncul kembali."}
            </p>
          )}
        </Card>

        <Card title="Gain & monitor" icon={<SlidersHorizontal size={16} />}>
          <Slider
            label="Input gain"
            value={gainDb}
            min={0}
            max={60}
            step={1}
            unit="dB"
            description="Menguatkan sinyal mentah sebelum diproses."
            onChange={setGainDb}
          />
          <Slider
            label="Monitor volume"
            value={monitorDb}
            min={-60}
            max={0}
            step={1}
            unit="dB"
            description="Volume keluaran ke headphone atau speaker."
            onChange={setMonitorDb}
          />
        </Card>

        <Card title="Mute" icon={<MicOff size={16} />}>
          <Toggle
            label="Mute mikrofon"
            description={`Membungkam monitor dan rekaman. Pintasan ${MUTE_HOTKEY.label}.`}
            checked={muted}
            onChange={onMutedChange}
          />
          <p className="mt-2 inline-flex items-center gap-1.5 rounded-md border border-white/10 bg-white/5 px-2 py-1 text-xs text-slate-300">
            <span
              aria-hidden="true"
              className={`h-1.5 w-1.5 rounded-full ${
                muted ? "bg-amber-300" : "bg-emerald-400"
              }`}
            />
            {muted ? "Mute aktif" : "Mikrofon aktif"}
          </p>
        </Card>

        <Card title="Level" icon={<Gauge size={16} />}>
          <LevelRow label="Raw (sebelum gain)" db={MOCK_LEVEL_DB.raw} />
          <LevelRow
            label="Processed"
            db={processedDb}
            accent
          />
          <p className="mt-2 inline-flex items-center gap-1.5 text-xs text-slate-500">
            <Volume2 size={13} aria-hidden="true" />
            Nilai level masih mock.
          </p>
        </Card>

        <Card
          title="Rantai audio"
          description="Urutan pemrosesan dari input sampai keluaran."
          icon={<AudioLines size={16} />}
        >
          <ol className="flex flex-wrap items-center gap-1.5" aria-label="Urutan rantai audio">
            {AUDIO_CHAIN.map((step, index) => (
              <li key={step} className="flex items-center gap-1.5">
                <span className="rounded-md border border-white/10 bg-white/5 px-2 py-1 text-xs text-slate-300">
                  {step}
                </span>
                {index < AUDIO_CHAIN.length - 1 ? (
                  <span aria-hidden="true" className="text-xs text-slate-500">
                    →
                  </span>
                ) : null}
              </li>
            ))}
          </ol>
        </Card>
      </div>
    </div>
  );
}
