import { useState } from "react";
import { AudioLines } from "lucide-react";
import { PageHeader } from "../components/PageHeader";
import { Card } from "../components/ui/Card";
import { Select } from "../components/ui/Select";
import { Slider } from "../components/ui/Slider";
import { Toggle } from "../components/ui/Toggle";
import {
  EQ_BANDS,
  EQ_CUSTOM_LABEL,
  EQ_CUSTOM_VALUE,
  EQ_DEFAULT_PRESET,
  EQ_GAIN_RANGE,
  EQ_PRESETS,
} from "../data/mock";
import type { EqBand, SelectOption } from "../types";

const PRESET_OPTIONS: SelectOption[] = [
  ...EQ_PRESETS.map((preset) => ({ value: preset.value, label: preset.label })),
  { value: EQ_CUSTOM_VALUE, label: EQ_CUSTOM_LABEL },
];

function formatFrequency(frequency: number) {
  if (frequency >= 1000) {
    const khz = frequency / 1000;
    return `${Number.isInteger(khz) ? khz : khz.toFixed(1)} kHz`;
  }
  return `${frequency} Hz`;
}

function createBands(): EqBand[] {
  return EQ_BANDS.map((band) => ({ ...band }));
}

export function EqualizerPage() {
  const [enabled, setEnabled] = useState(true);
  const [preset, setPreset] = useState(EQ_DEFAULT_PRESET);
  const [bands, setBands] = useState<EqBand[]>(createBands);

  const applyPreset = (value: string) => {
    setPreset(value);
    if (value === EQ_CUSTOM_VALUE) {
      return;
    }
    const selected = EQ_PRESETS.find((item) => item.value === value);
    if (!selected) {
      return;
    }
    setBands((current) =>
      current.map((band, index) => ({
        ...band,
        gain: selected.gains[index] ?? band.gain,
      })),
    );
  };

  const reset = () => {
    setBands(createBands());
    setPreset(EQ_DEFAULT_PRESET);
  };

  const updateBand = (id: string, gain: number) => {
    setBands((current) =>
      current.map((band) => (band.id === id ? { ...band, gain } : band)),
    );
    setPreset(EQ_CUSTOM_VALUE);
  };

  return (
    <div>
      <PageHeader
        title="Equalizer"
        description="Bentuk karakter suara dengan lima band frekuensi."
      />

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
            checked={enabled}
            onChange={setEnabled}
          />
          <Select
            label="Preset"
            value={preset}
            options={PRESET_OPTIONS}
            onChange={applyPreset}
            disabled={!enabled}
          />
        </div>

        <div className="mt-3 grid grid-cols-[repeat(auto-fit,minmax(min(100%,190px),1fr))] gap-x-6">
          {bands.map((band) => (
            <Slider
              key={band.id}
              label={`${band.label} · ${formatFrequency(band.frequency)}`}
              value={band.gain}
              min={EQ_GAIN_RANGE.min}
              max={EQ_GAIN_RANGE.max}
              step={EQ_GAIN_RANGE.step}
              unit="dB"
              disabled={!enabled}
              onChange={(gain) => updateBand(band.id, gain)}
            />
          ))}
        </div>
      </Card>
    </div>
  );
}
