import { useState } from "react";
import { Activity, Gauge, Shield, Zap } from "lucide-react";
import { PageHeader } from "../components/PageHeader";
import { Card } from "../components/ui/Card";
import { Slider } from "../components/ui/Slider";
import { Toggle } from "../components/ui/Toggle";
import { EFFECT_DEFAULTS } from "../data/mock";

export function EffectsPage() {
  const [fx, setFx] = useState(EFFECT_DEFAULTS);

  return (
    <div>
      <PageHeader
        title="Effects"
        description="Kendalikan pemrosesan dinamis di rantai audio."
      />

      <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,260px),1fr))] gap-4">
        <Card title="High-pass filter" icon={<Activity size={16} />}>
          <Toggle
            label="Aktifkan high-pass filter"
            description="Membuang frekuensi rendah di bawah titik cut-off."
            checked={fx.hpfEnabled}
            onChange={(value) => setFx((prev) => ({ ...prev, hpfEnabled: value }))}
          />
          <Slider
            label="Frekuensi cut-off"
            value={fx.hpfFrequency}
            min={20}
            max={300}
            step={1}
            unit="Hz"
            disabled={!fx.hpfEnabled}
            onChange={(value) =>
              setFx((prev) => ({ ...prev, hpfFrequency: value }))
            }
          />
        </Card>

        <Card title="Noise gate" icon={<Zap size={16} />}>
          <Toggle
            label="Aktifkan noise gate"
            description="Meredam sinyal yang berada di bawah ambang."
            checked={fx.gateEnabled}
            onChange={(value) =>
              setFx((prev) => ({ ...prev, gateEnabled: value }))
            }
          />
          <Slider
            label="Ambang gate"
            value={fx.gateThreshold}
            min={-80}
            max={0}
            step={1}
            unit="dB"
            disabled={!fx.gateEnabled}
            onChange={(value) =>
              setFx((prev) => ({ ...prev, gateThreshold: value }))
            }
          />
        </Card>

        <Card title="Compressor" icon={<Gauge size={16} />}>
          <Toggle
            label="Aktifkan compressor"
            description="Menstabilkan level sinyal yang terlalu dinamis."
            checked={fx.compressorEnabled}
            onChange={(value) =>
              setFx((prev) => ({ ...prev, compressorEnabled: value }))
            }
          />
          <Slider
            label="Ambang compressor"
            value={fx.compressorThreshold}
            min={-60}
            max={0}
            step={1}
            unit="dB"
            disabled={!fx.compressorEnabled}
            onChange={(value) =>
              setFx((prev) => ({ ...prev, compressorThreshold: value }))
            }
          />
          <Slider
            label="Rasio"
            value={fx.compressorRatio}
            min={1}
            max={10}
            step={0.5}
            unit=":1"
            disabled={!fx.compressorEnabled}
            onChange={(value) =>
              setFx((prev) => ({ ...prev, compressorRatio: value }))
            }
          />
        </Card>

        <Card title="Limiter" icon={<Shield size={16} />}>
          <Toggle
            label="Aktifkan limiter"
            description="Mencegah puncak sinyal melewati batas atas."
            checked={fx.limiterEnabled}
            onChange={(value) =>
              setFx((prev) => ({ ...prev, limiterEnabled: value }))
            }
          />
          <Slider
            label="Ceiling"
            value={fx.limiterCeiling}
            min={-12}
            max={0}
            step={0.5}
            unit="dB"
            disabled={!fx.limiterEnabled}
            onChange={(value) =>
              setFx((prev) => ({ ...prev, limiterCeiling: value }))
            }
          />
        </Card>
      </div>
    </div>
  );
}
