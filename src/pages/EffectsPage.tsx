import { useEffect, useRef, useState } from "react";
import { Activity, AudioLines, Gauge, Shield, TriangleAlert, Zap } from "lucide-react";
import { PageHeader } from "../components/PageHeader";
import { Card } from "../components/ui/Card";
import { Slider } from "../components/ui/Slider";
import { Toggle } from "../components/ui/Toggle";
import { EFFECT_DEFAULTS } from "../data/mock";
import { getEffects, isTauriRuntime, setEffects } from "../lib/tauri";
import type { EffectsParams } from "../types";

/** Jeda singkat sebelum mengirim perubahan slider ke backend. */
const APPLY_DELAY_MS = 60;

function sameEffects(a: EffectsParams, b: EffectsParams): boolean {
  return (
    a.hpfEnabled === b.hpfEnabled &&
    a.hpfFrequency === b.hpfFrequency &&
    a.rnnoiseEnabled === b.rnnoiseEnabled &&
    a.rnnoiseMix === b.rnnoiseMix &&
    a.gateEnabled === b.gateEnabled &&
    a.gateThreshold === b.gateThreshold &&
    a.gateAttack === b.gateAttack &&
    a.gateRelease === b.gateRelease &&
    a.compressorEnabled === b.compressorEnabled &&
    a.compressorThreshold === b.compressorThreshold &&
    a.compressorRatio === b.compressorRatio &&
    a.compressorAttack === b.compressorAttack &&
    a.compressorRelease === b.compressorRelease &&
    a.compressorMakeup === b.compressorMakeup &&
    a.limiterEnabled === b.limiterEnabled &&
    a.limiterCeiling === b.limiterCeiling
  );
}

function toErrorMessage(error: unknown): string {
  if (typeof error === "string") {
    return error;
  }
  if (error instanceof Error) {
    return error.message;
  }
  return "Gagal menerapkan pengaturan efek.";
}

export function EffectsPage() {
  const [fx, setFx] = useState<EffectsParams>(EFFECT_DEFAULTS);
  const [ready, setReady] = useState(!isTauriRuntime());
  const [error, setError] = useState<string | null>(null);
  const requestId = useRef(0);

  // Muat parameter yang benar-benar dipakai backend sebelum menerima perubahan.
  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }
    let cancelled = false;
    getEffects()
      .then((params) => {
        if (!cancelled) {
          setFx(params);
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
      setEffects(fx)
        .then((applied) => {
          if (id === requestId.current) {
            setError(null);
            if (!sameEffects(applied, fx)) {
              setFx(applied);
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
  }, [fx, ready]);

  // Muat ulang saat preset diterapkan dari halaman Settings.
  useEffect(() => {
    const reload = () => {
      if (!isTauriRuntime()) {
        return;
      }
      getEffects()
        .then((params) => setFx(params))
        .catch((reason) => setError(toErrorMessage(reason)));
    };
    window.addEventListener("audio-params-changed", reload);
    return () => window.removeEventListener("audio-params-changed", reload);
  }, []);

  const update = (patch: Partial<EffectsParams>) => {
    setFx((previous) => ({ ...previous, ...patch }));
  };

  return (
    <div>
      <PageHeader
        title="Effects"
        description="Kendalikan pemrosesan dinamis di rantai audio."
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

      <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,260px),1fr))] gap-4">
        <Card title="High-pass filter" icon={<Activity size={16} />}>
          <Toggle
            label="Aktifkan high-pass filter"
            description="Membuang frekuensi rendah di bawah titik cut-off."
            checked={fx.hpfEnabled}
            onChange={(value) => update({ hpfEnabled: value })}
          />
          <Slider
            label="Frekuensi cut-off"
            value={fx.hpfFrequency}
            min={40}
            max={300}
            step={1}
            unit="Hz"
            disabled={!fx.hpfEnabled}
            onChange={(value) => update({ hpfFrequency: value })}
          />
        </Card>

        <Card title="Noise reduction (RNNoise)" icon={<AudioLines size={16} />}>
          <Toggle
            label="Aktifkan RNNoise"
            description="Meredam kebisingan latar. Menambah latensi sekitar 10 ms (satu frame 480 sampel @48 kHz)."
            checked={fx.rnnoiseEnabled}
            onChange={(value) => update({ rnnoiseEnabled: value })}
          />
          <Slider
            label="Mix noise reduction"
            value={fx.rnnoiseMix}
            min={0}
            max={100}
            step={1}
            unit="%"
            description="0% hanya sinyal kering (tetap tertunda agar sejajar), 100% penuh hasil RNNoise."
            disabled={!fx.rnnoiseEnabled}
            onChange={(value) => update({ rnnoiseMix: value })}
          />
        </Card>

        <Card title="Noise gate" icon={<Zap size={16} />}>
          <Toggle
            label="Aktifkan noise gate"
            description="Meredam sinyal yang berada di bawah ambang."
            checked={fx.gateEnabled}
            onChange={(value) => update({ gateEnabled: value })}
          />
          <Slider
            label="Ambang gate"
            value={fx.gateThreshold}
            min={-80}
            max={0}
            step={1}
            unit="dB"
            disabled={!fx.gateEnabled}
            onChange={(value) => update({ gateThreshold: value })}
          />
          <Slider
            label="Gate attack"
            value={fx.gateAttack}
            min={0.1}
            max={100}
            step={0.1}
            unit="ms"
            disabled={!fx.gateEnabled}
            onChange={(value) => update({ gateAttack: value })}
          />
          <Slider
            label="Gate release"
            value={fx.gateRelease}
            min={10}
            max={1000}
            step={1}
            unit="ms"
            disabled={!fx.gateEnabled}
            onChange={(value) => update({ gateRelease: value })}
          />
        </Card>

        <Card title="Compressor" icon={<Gauge size={16} />}>
          <Toggle
            label="Aktifkan compressor"
            description="Menstabilkan level sinyal yang terlalu dinamis."
            checked={fx.compressorEnabled}
            onChange={(value) => update({ compressorEnabled: value })}
          />
          <Slider
            label="Ambang compressor"
            value={fx.compressorThreshold}
            min={-60}
            max={0}
            step={1}
            unit="dB"
            disabled={!fx.compressorEnabled}
            onChange={(value) => update({ compressorThreshold: value })}
          />
          <Slider
            label="Rasio"
            value={fx.compressorRatio}
            min={1}
            max={20}
            step={0.5}
            unit=":1"
            disabled={!fx.compressorEnabled}
            onChange={(value) => update({ compressorRatio: value })}
          />
          <Slider
            label="Compressor attack"
            value={fx.compressorAttack}
            min={0.1}
            max={100}
            step={0.1}
            unit="ms"
            disabled={!fx.compressorEnabled}
            onChange={(value) => update({ compressorAttack: value })}
          />
          <Slider
            label="Compressor release"
            value={fx.compressorRelease}
            min={10}
            max={1000}
            step={1}
            unit="ms"
            disabled={!fx.compressorEnabled}
            onChange={(value) => update({ compressorRelease: value })}
          />
          <Slider
            label="Makeup gain"
            value={fx.compressorMakeup}
            min={0}
            max={24}
            step={0.5}
            unit="dB"
            disabled={!fx.compressorEnabled}
            onChange={(value) => update({ compressorMakeup: value })}
          />
        </Card>

        <Card title="Limiter" icon={<Shield size={16} />}>
          <Toggle
            label="Aktifkan limiter"
            description="Mencegah puncak sinyal melewati batas atas."
            checked={fx.limiterEnabled}
            onChange={(value) => update({ limiterEnabled: value })}
          />
          <Slider
            label="Ceiling"
            value={fx.limiterCeiling}
            min={-12}
            max={0}
            step={0.5}
            unit="dB"
            disabled={!fx.limiterEnabled}
            onChange={(value) => update({ limiterCeiling: value })}
          />
        </Card>
      </div>
    </div>
  );
}
