import {
  AudioLines,
  Cable,
  Gauge,
  Headphones,
  Mic,
  MicOff,
  SlidersHorizontal,
  TriangleAlert,
  Volume2,
} from "lucide-react";
import { PageHeader } from "../components/PageHeader";
import { Card } from "../components/ui/Card";
import { Select } from "../components/ui/Select";
import { Slider } from "../components/ui/Slider";
import { Toggle } from "../components/ui/Toggle";
import { AUDIO_CHAIN, MUTE_HOTKEY } from "../data/mock";
import { looksLikeHeadphones, pickSampleRate } from "../lib/audio";
import type {
  AudioDeviceInfo,
  MeterPayload,
  MonitorStatus,
} from "../types";

interface ControlPageProps {
  device: AudioDeviceInfo | undefined;
  connected: boolean;
  muted: boolean;
  meter: MeterPayload | null;
  onMutedChange: (muted: boolean) => void;
  gainDb: number;
  onGainChange: (gainDb: number) => void;
  outputs: AudioDeviceInfo[];
  monitorEnabled: boolean;
  onMonitorEnabledChange: (enabled: boolean) => void;
  monitorOutputId: string;
  onMonitorOutputChange: (deviceId: string) => void;
  monitorVolume: number;
  onMonitorVolumeChange: (volume: number) => void;
  monitorStatus: MonitorStatus | null;
  virtualMicEnabled: boolean;
  onVirtualMicEnabledChange: (enabled: boolean) => void;
  virtualMicOutputId: string;
  onVirtualMicOutputChange: (deviceId: string) => void;
}

const MIN_DB = -60;

function formatDb(db: number | null) {
  return db !== null && Number.isFinite(db)
    ? `${db.toFixed(1)} dB`
    : "−∞ dB";
}

function dbToPercent(db: number | null) {
  if (db === null || !Number.isFinite(db)) {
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
  holdDb = null,
  accent = false,
}: {
  label: string;
  db: number | null;
  holdDb?: number | null;
  accent?: boolean;
}) {
  const percent = dbToPercent(db);
  const holdPercent = holdDb === null ? null : dbToPercent(holdDb);

  return (
    <div className="py-1.5">
      <div className="flex items-center justify-between gap-3 text-xs">
        <span className="text-slate-400">{label}</span>
        <span className="tabular-nums text-slate-200">{formatDb(db)}</span>
      </div>
      <div className="relative mt-1.5 h-2 w-full overflow-hidden rounded-full bg-white/5" aria-hidden="true">
        <div
          className={`h-full rounded-full transition-[width] duration-200 ${
            accent ? "bg-accent" : "bg-slate-500"
          }`}
          style={{ width: `${percent}%` }}
        />
        {holdPercent !== null ? (
          <div
            className="absolute inset-y-0 w-0.5 bg-white/80"
            style={{ left: `calc(${holdPercent}% - 1px)` }}
          />
        ) : null}
      </div>
    </div>
  );
}

export function ControlPage({
  device,
  connected,
  muted,
  meter,
  onMutedChange,
  gainDb,
  onGainChange,
  outputs,
  monitorEnabled,
  onMonitorEnabledChange,
  monitorOutputId,
  onMonitorOutputChange,
  monitorVolume,
  onMonitorVolumeChange,
  monitorStatus,
  virtualMicEnabled,
  onVirtualMicEnabledChange,
  virtualMicOutputId,
  onVirtualMicOutputChange,
}: ControlPageProps) {
  const clipping = meter?.clipping ?? false;

  const selectedOutput = outputs.find(
    (output) => output.id === monitorOutputId,
  );
  const outputDisconnected =
    monitorOutputId !== "" && selectedOutput === undefined;
  const usingHeadphones = looksLikeHeadphones(selectedOutput?.name);
  const monitorToggleDisabled =
    outputs.length === 0 ||
    (!monitorEnabled && (!connected || outputDisconnected));

  const outputOptions = outputs.map((output) => ({
    value: output.id,
    label: output.isDefault ? `${output.name} (default)` : output.name,
  }));
  if (outputDisconnected) {
    outputOptions.unshift({
      value: monitorOutputId,
      label: "Output terpilih (terputus)",
    });
  }
  if (outputOptions.length === 0) {
    outputOptions.push({ value: "", label: "Tidak ada perangkat output" });
  }

  const virtualOutputs = outputs.filter((output) => output.isVirtual);
  const selectedVirtualOutput = outputs.find(
    (output) => output.id === virtualMicOutputId,
  );
  const virtualOutputDisconnected =
    virtualMicOutputId !== "" && selectedVirtualOutput === undefined;
  const virtualOutputOptions = outputs.map((output) => ({
    value: output.id,
    label: output.isVirtual
      ? `${output.name} (virtual)`
      : output.isDefault
        ? `${output.name} (default)`
        : output.name,
  }));
  if (virtualOutputOptions.length === 0) {
    virtualOutputOptions.push({
      value: "",
      label: "Tidak ada perangkat output",
    });
  } else if (virtualMicOutputId === "") {
    virtualOutputOptions.unshift({
      value: "",
      label: "Pilih perangkat kabel virtual…",
    });
  }
  const virtualToggleDisabled =
    !virtualMicEnabled &&
    (!connected || virtualMicOutputId === "" || virtualOutputDisconnected);

  let monitorStateText: string | null = null;
  if (monitorEnabled) {
    if (monitorStatus?.active) {
      const rateInfo =
        monitorStatus.inputSampleRate !== monitorStatus.outputSampleRate
          ? ` · ${formatRate(monitorStatus.inputSampleRate)} → ${formatRate(monitorStatus.outputSampleRate)}`
          : "";
      const dropInfo =
        monitorStatus.droppedSamples > 0
          ? ` · drop ${monitorStatus.droppedSamples}`
          : "";
      monitorStateText = `Latensi antrean ${monitorStatus.latencyMs.toFixed(1)} ms${rateInfo} · underrun ${monitorStatus.underrunFrames}${dropInfo}`;
    } else if (connected) {
      monitorStateText = "Menyiapkan stream monitor…";
    } else {
      monitorStateText = "Menunggu mikrofon tersambung kembali.";
    }
  }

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
            min={-24}
            max={24}
            step={1}
            unit="dB"
            description="Menguatkan sinyal mentah sebelum diproses, dengan smoothing agar tanpa klik."
            onChange={onGainChange}
          />

          <div className="mt-2 border-t border-white/10 pt-2">
            <Toggle
              label="Monitoring"
              description="Dengar mikrofon lewat output. Default mati."
              checked={monitorEnabled}
              onChange={onMonitorEnabledChange}
              disabled={monitorToggleDisabled}
            />
          </div>

          <div className="mt-2">
            <Select
              label="Output monitor"
              value={monitorOutputId}
              options={outputOptions}
              onChange={onMonitorOutputChange}
              disabled={outputs.length === 0}
              hint={
                outputDisconnected
                  ? "Output yang dipilih sudah terputus. Pilih perangkat lain."
                  : undefined
              }
            />
          </div>

          <Slider
            label="Monitor volume"
            value={monitorVolume}
            min={0}
            max={100}
            step={1}
            unit="%"
            description="Volume keluaran monitor (0–100%), dihaluskan agar tidak klik."
            onChange={onMonitorVolumeChange}
          />

          {monitorEnabled && !usingHeadphones ? (
            <div
              role="alert"
              className="mt-2 flex items-start gap-2 rounded-lg border border-amber-400/20 bg-amber-400/10 px-3 py-2 text-xs leading-5 text-amber-200"
            >
              <TriangleAlert
                size={14}
                aria-hidden="true"
                className="mt-0.5 shrink-0"
              />
              <span>
                {outputDisconnected
                  ? "Perangkat output terpilih terputus. Pilih output lain atau matikan monitoring."
                  : "Peringatan feedback: output ini terdeteksi bukan headphone. Gunakan headphone atau matikan monitoring untuk menghindari suara melengking."}
              </span>
            </div>
          ) : null}

          {monitorEnabled && usingHeadphones ? (
            <p className="mt-2 inline-flex items-center gap-1.5 text-xs text-emerald-300">
              <Headphones size={13} aria-hidden="true" />
              Headphone terdeteksi
            </p>
          ) : null}

          {monitorStateText ? (
            <p
              role="status"
              className="mt-2 text-xs leading-5 tabular-nums text-slate-400"
            >
              {monitorStateText}
            </p>
          ) : null}
        </Card>

        <Card title="Virtual Mic Output" icon={<Cable size={16} />}>
          <Toggle
            label="Kirim ke Virtual Mic"
            description="Kirim suara terproses ke perangkat kabel virtual agar bisa dipilih di Discord, Zoom, atau OBS. Terpisah dari monitor headphone."
            checked={virtualMicEnabled}
            onChange={onVirtualMicEnabledChange}
            disabled={virtualToggleDisabled}
          />
          <div className="mt-2">
            <Select
              label="Perangkat target"
              value={virtualMicOutputId}
              options={virtualOutputOptions}
              onChange={onVirtualMicOutputChange}
              disabled={outputs.length === 0}
              hint={
                virtualOutputs.length > 0
                  ? `${virtualOutputs.length} perangkat kabel virtual terdeteksi.`
                  : "Belum ada kabel virtual terdeteksi."
              }
            />
          </div>
          {virtualOutputs.length === 0 ? (
            <p className="mt-2 rounded-lg border border-white/10 bg-[#11141a] px-3 py-2 text-xs leading-5 text-slate-400">
              Pasang kabel virtual terlebih dahulu:{" "}
              <strong className="text-slate-200">VB-CABLE</strong> (Windows,
              pilih <code className="text-slate-300">CABLE Input</code>),{" "}
              <strong className="text-slate-200">BlackHole</strong> (macOS),
              atau virtual sink{" "}
              <strong className="text-slate-200">PipeWire/PulseAudio</strong>{" "}
              (Linux).
            </p>
          ) : (
            <p className="mt-2 text-xs leading-5 text-slate-400">
              Di Discord/Zoom/OBS, pilih pasangan input dari kabel virtual ini
              (mis. <code className="text-slate-300">CABLE Output</code>).
            </p>
          )}
        </Card>

        <Card title="Mute" icon={<MicOff size={16} />}>
          <Toggle
            label="Mute mikrofon"
            description={`Membungkam monitor dan rekaman secara instan. Pintasan ${MUTE_HOTKEY.label}.`}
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
          <LevelRow
            label="Peak (raw, sebelum gain)"
            db={meter?.peakDb ?? null}
            holdDb={meter?.peakHoldDb ?? null}
            accent
          />
          <LevelRow label="RMS" db={meter?.rmsDb ?? null} />
          <div className="mt-2 flex flex-wrap items-center justify-between gap-2 text-xs">
            <span className="inline-flex items-center gap-1.5 rounded-md border border-white/10 bg-white/5 px-2 py-1">
              <span
                aria-hidden="true"
                className={`h-1.5 w-1.5 rounded-full ${
                  clipping ? "bg-red-400" : "bg-slate-600"
                }`}
              />
              <span className={clipping ? "text-red-300" : "text-slate-400"}>
                {clipping ? "Clipping" : "Level aman"}
              </span>
            </span>
            <span className="tabular-nums text-slate-400">
              Peak hold {formatDb(meter?.peakHoldDb ?? null)}
            </span>
          </div>
          <p className="mt-2 inline-flex items-center gap-1.5 text-xs text-slate-500">
            <Volume2 size={13} aria-hidden="true" />
            {meter
              ? "Raw sebelum gain, dBFS dengan lantai −60 dB."
              : "Menunggu sinyal audio dari perangkat."}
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
