import { useEffect, useState } from "react";
import { AudioLines, Keyboard, Mic, Settings } from "lucide-react";
import { PageHeader } from "../components/PageHeader";
import { Card } from "../components/ui/Card";
import { Select } from "../components/ui/Select";
import { Toggle } from "../components/ui/Toggle";
import {
  APP_NAME,
  APP_VERSION,
  BUFFER_SIZE_OPTIONS,
  LANGUAGE_OPTIONS,
  SETTINGS_DEFAULTS,
} from "../data/mock";
import {
  hotkeyFromLabel,
  shortcutFromKeyboardEvent,
} from "../lib/hotkey";
import type { HotkeyStatus } from "../types";

interface SettingsPageProps {
  hotkey: HotkeyStatus;
  onHotkeyChange: (shortcut: string) => Promise<void>;
}

function toErrorMessage(error: unknown): string {
  if (typeof error === "string") {
    return error;
  }
  if (error instanceof Error) {
    return error.message;
  }
  return "Gagal mengubah pintasan mute.";
}

export function SettingsPage({ hotkey, onHotkeyChange }: SettingsPageProps) {
  const [settings, setSettings] = useState(SETTINGS_DEFAULTS);
  const [recording, setRecording] = useState(false);
  const [saving, setSaving] = useState(false);
  const [hotkeyError, setHotkeyError] = useState<string | null>(null);

  useEffect(() => {
    if (!recording) {
      return;
    }
    const handleKeyDown = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "Escape") {
        setRecording(false);
        setHotkeyError(null);
        return;
      }
      if (saving) {
        return;
      }
      const hasModifier =
        event.ctrlKey || event.shiftKey || event.altKey || event.metaKey;
      const combo = shortcutFromKeyboardEvent(event);
      if (!combo) {
        if (!hasModifier && event.code) {
          setHotkeyError(
            "Gunakan minimal satu tombol pengubah (Ctrl, Shift, Alt, atau Super) ditambah tombol lain.",
          );
        }
        return;
      }
      setSaving(true);
      setHotkeyError(null);
      onHotkeyChange(combo)
        .then(() => {
          setRecording(false);
          setSaving(false);
        })
        .catch((reason) => {
          setSaving(false);
          setHotkeyError(toErrorMessage(reason));
        });
    };
    window.addEventListener("keydown", handleKeyDown, true);
    return () => window.removeEventListener("keydown", handleKeyDown, true);
  }, [recording, saving, onHotkeyChange]);

  const displayError = hotkeyError ?? hotkey.error;
  const hotkeyParts = hotkeyFromLabel(hotkey.shortcut).keys;

  return (
    <div>
      <PageHeader
        title="Settings"
        description="Preferensi aplikasi dan audio. Sebagian nilai masih mock."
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
            <p className="text-xs font-medium text-slate-400">
              Pintasan mute global
            </p>
            <div className="mt-1.5 flex flex-wrap items-center gap-1">
              {recording ? (
                <span className="text-xs text-accent">
                  {saving
                    ? "Menyimpan…"
                    : "Tekan kombinasi tombol baru, Esc untuk batal."}
                </span>
              ) : (
                hotkeyParts.map((key) => (
                  <kbd
                    key={key}
                    className="rounded border border-white/10 bg-[#11141a] px-2 py-1 font-sans text-xs text-slate-200"
                  >
                    {key}
                  </kbd>
                ))
              )}
            </div>
            <div className="mt-2 flex items-center gap-2">
              <button
                type="button"
                onClick={() => {
                  setHotkeyError(null);
                  setRecording((previous) => !previous);
                }}
                disabled={saving}
                className="inline-flex items-center gap-1.5 rounded-lg border border-white/10 px-2.5 py-1 text-xs font-medium text-slate-300 transition-colors hover:border-white/20 hover:bg-white/5 hover:text-slate-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent disabled:cursor-not-allowed disabled:opacity-50"
              >
                <Keyboard size={13} aria-hidden="true" />
                {recording ? "Batal" : "Ubah"}
              </button>
              {!hotkey.registered && !displayError ? (
                <span className="text-[11px] text-amber-300">
                  Belum terdaftar di sistem
                </span>
              ) : null}
            </div>
            {displayError ? (
              <p role="alert" className="mt-2 text-xs leading-5 text-amber-300">
                {displayError}
              </p>
            ) : null}
            <p className="mt-2 text-[11px] leading-5 text-slate-500">
              Pintasan berlaku saat jendela tidak aktif. Di Linux Wayland,
              dukungan pintasan global bergantung pada compositor sehingga
              mungkin tidak berfungsi.
            </p>
          </div>
        </Card>

        <Card title="Tentang" icon={<Mic size={16} />}>
          <p className="text-sm font-medium text-slate-100">{APP_NAME}</p>
          <p className="mt-0.5 text-xs text-slate-400">Versi {APP_VERSION}</p>
          <p className="mt-3 text-xs leading-5 text-slate-400">
            Beberapa pengaturan umum dan audio di halaman ini masih berupa mock
            dan akan disambungkan pada sesi berikutnya.
          </p>
        </Card>
      </div>
    </div>
  );
}
