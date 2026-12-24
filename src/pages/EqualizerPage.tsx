import { useEffect, useRef, useState } from "react";
import { AudioLines, TriangleAlert } from "lucide-react";
import { EqCurve } from "../components/EqCurve";
import { PageHeader } from "../components/PageHeader";
import { Card } from "../components/ui/Card";
import { Select } from "../components/ui/Select";
import { Slider } from "../components/ui/Slider";
import { Toggle } from "../components/ui/Toggle";
import {
  createDefaultEqBands,
  DEFAULT_EQ_BANDS,
  EQ_CUSTOM_LABEL,
  EQ_CUSTOM_VALUE,
  EQ_DEFAULT_PRESET,
  EQ_FREQUENCY_RANGE,
  EQ_GAIN_RANGE,
  EQ_PRESETS,
  EQ_Q_RANGE,
} from "../data/eqPresets";
import { getEq, isTauriRuntime, setEq } from "../lib/tauri";
import type {
  EqBandParams,
  EqFilterType,
  EqParams,
  SelectOption,
} from "../types";

/** Jeda singkat sebelum mengirim perubahan ke backend. */
const APPLY_DELAY_MS = 60;

type EqMode = "simple" | "pro";

const PRESET_OPTIONS: SelectOption[] = [
  ...EQ_PRESETS.map((preset) => ({ value: preset.value, label: preset.label })),
  { value: EQ_CUSTOM_VALUE, label: EQ_CUSTOM_LABEL },
];

const FILTER_TYPE_OPTIONS: SelectOption[] = [
  { value: "peaking", label: "Peaking" },
  { value: "lowShelf", label: "Low shelf" },
  { value: "highShelf", label: "High shelf" },
];

function createDefaultEq(): EqParams {
  return { enabled: true, bands: createDefaultEqBands() };
}

function formatFrequency(frequency: number) {
  if (frequency >= 1000) {
    const khz = frequency / 1000;
    return `${Number.isInteger(khz) ? khz : khz.toFixed(1)} kHz`;
  }
  return `${Math.round(frequency)} Hz`;
}

function sameEq(a: EqParams, b: EqParams): boolean {
  if (a.enabled !== b.enabled || a.bands.length !== b.bands.length) {
    return false;
  }
  return a.bands.every((band, index) => {
    const other = b.bands[index];
    return (
      other !== undefined &&
      band.filterType === other.filterType &&
      band.frequency === other.frequency &&
      band.gainDb === other.gainDb &&
      band.q === other.q
    );
  });
}

function usesDefaultBandShape(bands: EqBandParams[]): boolean {
  if (bands.length !== DEFAULT_EQ_BANDS.length) {
    return false;
  }
  return bands.every((band, index) => {
    const fallback = DEFAULT_EQ_BANDS[index];
    return (
      band.filterType === fallback.filterType &&
      Math.abs(band.frequency - fallback.frequency) < 1e-3 &&
      Math.abs(band.q - fallback.q) < 1e-3
    );
  });
}

function detectPreset(bands: EqBandParams[]): string {
  if (!usesDefaultBandShape(bands)) {
    return EQ_CUSTOM_VALUE;
  }
  const found = EQ_PRESETS.find((preset) =>
    bands.every(
      (band, index) =>
        Math.abs(band.gainDb - (preset.gains[index] ?? 0)) < 1e-3,
    ),
  );
  return found ? found.value : EQ_CUSTOM_VALUE;
}

function toErrorMessage(error: unknown): string {
  if (typeof error === "string") {
    return error;
  }
  if (error instanceof Error) {
    return error.message;
  }
  return "Gagal menerapkan pengaturan equalizer.";
}

export function EqualizerPage() {
  const [eq, setEqState] = useState<EqParams>(createDefaultEq);
  const [preset, setPreset] = useState(EQ_DEFAULT_PRESET);
  const [mode, setMode] = useState<EqMode>("simple");
  const [ready, setReady] = useState(!isTauriRuntime());
  const [error, setError] = useState<string | null>(null);
  const requestId = useRef(0);

  // Muat parameter yang benar-benar dipakai backend sebelum menerima perubahan.
  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }
    let cancelled = false;
    getEq()
      .then((params) => {
        if (!cancelled) {
          setEqState(params);
          setPreset(detectPreset(params.bands));
          setReady(true);
        }
      })
      .catch((reason) => {
        if (!cancelled) {
          setError(toErrorMessage(reason));
          setReady(true);
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  // Kirim perubahan ke backend secara berurutan; respons terbaru menang.
  useEffect(() => {
    if (!isTauriRuntime() || !ready) {
      return;
    }
    const id = ++requestId.current;
    const timer = window.setTimeout(() => {
      setEq(eq)
        .then((applied) => {
          if (id === requestId.current) {
            setError(null);
            if (!sameEq(applied, eq)) {
              setEqState(applied);
            }
          }
        })
        .catch((reason) => {
          if (id === requestId.current) {
            setError(toErrorMessage(reason));
          }
        });
    }, APPLY_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [eq, ready]);

  // Muat ulang saat preset EQ+DSP diterapkan dari halaman Settings.
  useEffect(() => {
    const reload = () => {
      if (!isTauriRuntime()) {
        return;
      }
      getEq()
        .then((params) => {
          setEqState(params);
          setPreset(detectPreset(params.bands));
        })
        .catch((reason) => setError(toErrorMessage(reason)));
    };
    window.addEventListener("audio-params-changed", reload);
    return () => window.removeEventListener("audio-params-changed", reload);
  }, []);

  const applyPreset = (value: string) => {
    setPreset(value);
    if (value === EQ_CUSTOM_VALUE) {
      return;
    }
    const selected = EQ_PRESETS.find((item) => item.value === value);
    if (!selected) {
      return;
    }
    setEqState((previous) => ({
      enabled: previous.enabled,
      bands: DEFAULT_EQ_BANDS.map((band, index) => ({
        ...band,
        gainDb: selected.gains[index] ?? 0,
      })),
    }));
  };

  const updateBand = (index: number, patch: Partial<EqBandParams>) => {
    setEqState((previous) => ({
      enabled: previous.enabled,
      bands: previous.bands.map((band, bandIndex) =>
        bandIndex === index ? { ...band, ...patch } : band,
      ),
    }));
    setPreset(EQ_CUSTOM_VALUE);
  };

  const reset = () => {
    setEqState((previous) => ({
      enabled: previous.enabled,
      bands: createDefaultEqBands(),
    }));
    setPreset(EQ_DEFAULT_PRESET);
  };

  const toggleEnabled = (enabled: boolean) => {
    setEqState((previous) => ({ ...previous, enabled }));
  };

  return (
    <div>
      <PageHeader
        title="Equalizer"
        description="Bentuk karakter suara dengan delapan band frekuensi."
      />

      {error ? (
        <div
          role="alert"
          className="mb-4 flex items-start gap-2 rounded-lg border border-amber-400/20 bg-amber-400/10 px-3 py-2 text-xs leading-5 text-amber-200"
        >
          <TriangleAlert
            size={14}
            aria-hidden="true"
            className="mt-0.5 shrink-0"
          />
          <span>{error}</span>
        </div>
      ) : null}

      <Card
        title="Equalizer"
        description="Preset mengisi nilai band; mengubah satu band membuat preset menjadi kustom."
        icon={<AudioLines size={16} />}
        action={
          <button
            type="button"
            onClick={reset}
            className="rounded-lg border border-white/10 px-2.5 py-1 text-xs font-medium text-slate-300 transition-colors hover:border-white/20 hover:bg-white/5 hover:text-slate-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent"
          >
            Reset
          </button>
        }
      >
        <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,220px),1fr))] items-start gap-x-6">
          <Toggle
            label="Aktifkan equalizer"
            description="Menonaktifkan EQ akan melewati band tanpa memproses."
            checked={eq.enabled}
            onChange={toggleEnabled}
          />
          <div>
            <p className="mb-1 text-xs font-medium text-slate-400">Mode</p>
            <div
              role="group"
              aria-label="Mode equalizer"
              className="inline-flex rounded-lg border border-white/10 bg-[#11141a] p-1"
            >
              {(["simple", "pro"] as const).map((value) => (
                <button
                  key={value}
                  type="button"
                  aria-pressed={mode === value}
                  onClick={() => setMode(value)}
                  className={`rounded-md px-3 py-1 text-xs font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent ${
                    mode === value
                      ? "bg-accent text-[#0f1115]"
                      : "text-slate-300 hover:bg-white/5 hover:text-slate-100"
                  }`}
                >
                  {value === "simple" ? "Simple" : "Pro"}
                </button>
              ))}
            </div>
          </div>
          {mode === "simple" ? (
            <Select
              label="Preset"
              value={preset}
              options={PRESET_OPTIONS}
              onChange={applyPreset}
              disabled={!eq.enabled}
            />
          ) : null}
        </div>

        <div className="mt-4 rounded-xl border border-white/10 bg-card p-2">
          <EqCurve
            bands={eq.bands}
            active={eq.enabled}
            editable={mode === "pro"}
            disabled={!eq.enabled}
            onChangeBand={updateBand}
          />
          <p className="px-2 pb-1 text-[11px] leading-5 text-slate-500">
            {mode === "pro"
              ? "Seret titik band untuk mengubah frekuensi (kiri/kanan) dan gain (atas/bawah). Gunakan tombol panah saat titik difokuskan."
              : "Pilih preset atau atur gain tiap band. Mode Pro menampilkan kontrol frekuensi dan Q serta kurva yang bisa di-drag."}
          </p>
        </div>

        {mode === "simple" ? (
          <div className="mt-3 grid grid-cols-[repeat(auto-fit,minmax(min(100%,190px),1fr))] gap-x-6">
            {eq.bands.map((band, index) => (
              <Slider
                key={index}
                label={`${index + 1} · ${formatFrequency(band.frequency)}`}
                value={band.gainDb}
                min={EQ_GAIN_RANGE.min}
                max={EQ_GAIN_RANGE.max}
                step={EQ_GAIN_RANGE.step}
                unit="dB"
                disabled={!eq.enabled}
                onChange={(gainDb) => updateBand(index, { gainDb })}
              />
            ))}
          </div>
        ) : (
          <div className="mt-3 grid grid-cols-[repeat(auto-fit,minmax(min(100%,260px),1fr))] gap-3">
            {eq.bands.map((band, index) => (
              <div
                key={index}
                className="rounded-xl border border-white/10 bg-[#11141a] p-3"
              >
                <p className="text-xs font-semibold text-slate-200">
                  Band {index + 1} · {formatFrequency(band.frequency)}
                </p>
                <div className="mt-2">
                  <Select
                    label="Jenis filter"
                    value={band.filterType}
                    options={FILTER_TYPE_OPTIONS}
                    disabled={!eq.enabled}
                    onChange={(value) =>
                      updateBand(index, { filterType: value as EqFilterType })
                    }
                  />
                </div>
                <Slider
                  label="Frekuensi"
                  value={band.frequency}
                  min={EQ_FREQUENCY_RANGE.min}
                  max={EQ_FREQUENCY_RANGE.max}
                  step={1}
                  unit="Hz"
                  disabled={!eq.enabled}
                  onChange={(frequency) => updateBand(index, { frequency })}
                />
                <Slider
                  label="Gain"
                  value={band.gainDb}
                  min={EQ_GAIN_RANGE.min}
                  max={EQ_GAIN_RANGE.max}
                  step={EQ_GAIN_RANGE.step}
                  unit="dB"
                  disabled={!eq.enabled}
                  onChange={(gainDb) => updateBand(index, { gainDb })}
                />
                <Slider
                  label="Q"
                  value={band.q}
                  min={EQ_Q_RANGE.min}
                  max={EQ_Q_RANGE.max}
                  step={EQ_Q_RANGE.step}
                  disabled={!eq.enabled}
                  onChange={(q) => updateBand(index, { q })}
                />
              </div>
            ))}
          </div>
        )}
      </Card>
    </div>
  );
}
