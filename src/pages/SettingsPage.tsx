import { useState } from "react";
import { AudioLines, Mic, Settings } from "lucide-react";
import { PageHeader } from "../components/PageHeader";
import { Card } from "../components/ui/Card";
import { Select } from "../components/ui/Select";
import { Toggle } from "../components/ui/Toggle";
import {
  APP_NAME,
  APP_VERSION,
  BUFFER_SIZE_OPTIONS,
  LANGUAGE_OPTIONS,
  MUTE_HOTKEY,
  SETTINGS_DEFAULTS,
} from "../data/mock";

export function SettingsPage() {
  const [settings, setSettings] = useState(SETTINGS_DEFAULTS);

  return (
    <div>
      <PageHeader
        title="Settings"
        description="Preferensi aplikasi dan audio. Semua nilai masih mock."
      />

      <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,260px),1fr))] gap-4">
        <Card title="Umum" icon={<Settings size={16} />}>
          <Select
            label="Bahasa"
            value={settings.language}
            options={LANGUAGE_OPTIONS}
            onChange={(value) =>
              setSettings((prev) => ({ ...prev, language: value }))
            }
          />
          <div className="mt-2">
            <Toggle
              label="Jalankan saat login"
              description="Buka aplikasi otomatis saat masuk ke sistem."
              checked={settings.launchAtLogin}
              onChange={(value) =>
                setSettings((prev) => ({ ...prev, launchAtLogin: value }))
              }
            />
            <Toggle
              label="Notifikasi"
              description="Tampilkan pemberitahuan status rekaman."
              checked={settings.notifications}
              onChange={(value) =>
                setSettings((prev) => ({ ...prev, notifications: value }))
              }
            />
          </div>
        </Card>

        <Card title="Audio" icon={<AudioLines size={16} />}>
          <Select
            label="Ukuran buffer"
            value={settings.bufferSize}
            options={BUFFER_SIZE_OPTIONS}
            hint="Ukuran lebih kecil menurunkan latensi tetapi lebih membebani CPU."
            onChange={(value) =>
              setSettings((prev) => ({ ...prev, bufferSize: value }))
            }
          />
          <div className="mt-4">
            <p className="text-xs text-slate-400">Pintasan mute</p>
            <div className="mt-1.5 flex flex-wrap items-center gap-1">
              {MUTE_HOTKEY.keys.map((key) => (
                <kbd
                  key={key}
                  className="rounded border border-white/10 bg-[#11141a] px-2 py-1 font-sans text-xs text-slate-200"
                >
                  {key}
                </kbd>
              ))}
            </div>
          </div>
        </Card>

        <Card title="Tentang" icon={<Mic size={16} />}>
          <p className="text-sm font-medium text-slate-100">{APP_NAME}</p>
          <p className="mt-0.5 text-xs text-slate-400">Versi {APP_VERSION}</p>
          <p className="mt-3 text-xs leading-5 text-slate-400">
            Antarmuka ini menggunakan data mock. Daftar dan pemrosesan audio
            nyata akan tersambung ke backend Tauri pada sesi berikutnya.
          </p>
        </Card>
      </div>
    </div>
  );
}
