import { useCallback, useEffect, useMemo, useState } from "react";
import {
  AudioLines,
  Cable,
  Keyboard,
  Mic,
  Pencil,
  Save,
  Settings,
  SlidersHorizontal,
  Trash2,
} from "lucide-react";
import { PageHeader } from "../components/PageHeader";
import { Card } from "../components/ui/Card";
import { Select } from "../components/ui/Select";
import { Toggle } from "../components/ui/Toggle";
import {
  APP_NAME,
  APP_VERSION,
} from "../data/mock";
import {
  hotkeyFromLabel,
  shortcutFromKeyboardEvent,
} from "../lib/hotkey";
import {
  deletePreset,
  getEffects,
  getEq,
  getPresets,
  getSettings,
  isTauriRuntime,
  savePreset,
  saveSettings,
  setEffects,
  setEq,
} from "../lib/tauri";
import type {
  AppSettings,
  AudioDeviceInfo,
  HotkeyStatus,
  Preset,
} from "../types";

interface SettingsPageProps {
  hotkey: HotkeyStatus;
  onHotkeyChange: (shortcut: string) => Promise<void>;
  device: AudioDeviceInfo | undefined;
  outputs: AudioDeviceInfo[];
  virtualMicEnabled: boolean;
  onVirtualMicEnabledChange: (enabled: boolean) => void;
  virtualMicOutputId: string;
  onVirtualMicOutputChange: (deviceId: string) => void;
}

const DEFAULT_SETTINGS: AppSettings = {
  version: 1,
  muteHotkey: "Ctrl+Shift+M",
  sampleRate: 48000,
  bufferSize: 0,
  recordingDir: "",
  recordingSampleRate: 48000,
  recordingBitDepth: 24,
  recordingSource: "processed",
  recordingMaxSeconds: 3600,
};

const FALLBACK_RATES = [44100, 48000];
const FALLBACK_BUFFERS = [64, 128, 256, 512, 1024, 2048];

function toErrorMessage(error: unknown): string {
  if (typeof error === "string") {
    return error;
  }
  if (error instanceof Error) {
    return error.message;
  }
  return "Terjadi kesalahan pada pengaturan.";
}

export function SettingsPage({
  hotkey,
  onHotkeyChange,
  device,
  outputs,
  virtualMicEnabled,
  onVirtualMicEnabledChange,
  virtualMicOutputId,
  onVirtualMicOutputChange,
}: SettingsPageProps) {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [settingsError, setSettingsError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [recording, setRecording] = useState(false);
  const [saving, setSaving] = useState(false);
  const [hotkeyError, setHotkeyError] = useState<string | null>(null);

  const [presets, setPresets] = useState<Preset[]>([]);
  const [presetWarning, setPresetWarning] = useState<string | null>(null);
  const [presetError, setPresetError] = useState<string | null>(null);
  const [presetName, setPresetName] = useState("");
  const [presetBusy, setPresetBusy] = useState(false);

  useEffect(() => {
    if (!isTauriRuntime()) {
      setLoading(false);
      return;
    }
    let disposed = false;
    Promise.all([getSettings(), getPresets()])
      .then(([settingsPayload, presetsPayload]) => {
        if (disposed) {
          return;
        }
        setSettings(settingsPayload.settings);
        if (settingsPayload.warning) {
          setSettingsError(settingsPayload.warning);
        }
        setPresets(presetsPayload.presets);
        if (presetsPayload.warning) {
          setPresetWarning(presetsPayload.warning);
        }
      })
      .catch((reason) => {
        if (!disposed) {
          setSettingsError(toErrorMessage(reason));
        }
      })
      .finally(() => {
        if (!disposed) {
          setLoading(false);
        }
      });
    return () => {
      disposed = true;
    };
  }, []);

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

  const persistSettings = useCallback(async (next: AppSettings) => {
    setSettings(next);
    if (!isTauriRuntime()) {
      return;
    }
    try {
      const payload = await saveSettings(next);
      setSettings(payload.settings);
      setSettingsError(payload.warning);
    } catch (reason) {
      setSettingsError(toErrorMessage(reason));
    }
  }, []);

  const sampleRateOptions = useMemo(() => {
    const rates = device?.sampleRates?.length ? device.sampleRates : FALLBACK_RATES;
    const all = rates.includes(settings.sampleRate)
      ? rates
      : [settings.sampleRate, ...rates];
    return all.map((rate) => ({
      value: String(rate),
      label: `${rate / 1000} kHz`,
    }));
  }, [device, settings.sampleRate]);

  const bufferSizeOptions = useMemo(() => {
    const sizes = device?.bufferSizes?.length
      ? device.bufferSizes
      : FALLBACK_BUFFERS;
    const all = settings.bufferSize > 0 && !sizes.includes(settings.bufferSize)
      ? [settings.bufferSize, ...sizes]
      : sizes;
    return [
      { value: "0", label: "Default perangkat" },
      ...all.map((size) => ({ value: String(size), label: `${size} frame` })),
    ];
  }, [device, settings.bufferSize]);

  const saveCurrentPreset = useCallback(async () => {
    const name = presetName.trim();
    if (name === "") {
      setPresetError("Nama preset tidak boleh kosong.");
      return;
    }
    if (!isTauriRuntime()) {
      setPresetError("Preset hanya tersedia di aplikasi desktop.");
      return;
    }
    setPresetBusy(true);
    setPresetError(null);
    try {
      const [eq, effects] = await Promise.all([getEq(), getEffects()]);
      const payload = await savePreset({ id: null, name, eq, effects });
      setPresets(payload.presets);
      setPresetWarning(payload.warning);
      setPresetName("");
    } catch (reason) {
      setPresetError(toErrorMessage(reason));
    } finally {
      setPresetBusy(false);
    }
  }, [presetName]);

  const loadPreset = useCallback(async (preset: Preset) => {
    setPresetBusy(true);
    setPresetError(null);
    try {
      await setEq(preset.eq);
      await setEffects(preset.effects);
      window.dispatchEvent(new Event("audio-params-changed"));
    } catch (reason) {
      setPresetError(toErrorMessage(reason));
    } finally {
      setPresetBusy(false);
    }
  }, []);

  const renamePreset = useCallback(async (preset: Preset) => {
    const nextName = window.prompt("Nama baru preset:", preset.name);
    if (nextName === null || nextName.trim() === "" || nextName === preset.name) {
      return;
    }
    setPresetBusy(true);
    setPresetError(null);
    try {
      const payload = await savePreset({
        id: preset.id,
        name: nextName.trim(),
        eq: preset.eq,
        effects: preset.effects,
      });
      setPresets(payload.presets);
      setPresetWarning(payload.warning);
    } catch (reason) {
      setPresetError(toErrorMessage(reason));
    } finally {
      setPresetBusy(false);
    }
  }, []);

  const removePreset = useCallback(async (preset: Preset) => {
    if (!window.confirm(`Hapus preset "${preset.name}"?`)) {
      return;
    }
    setPresetBusy(true);
    setPresetError(null);
    try {
      const payload = await deletePreset(preset.id);
      setPresets(payload.presets);
      setPresetWarning(payload.warning);
    } catch (reason) {
      setPresetError(toErrorMessage(reason));
    } finally {
      setPresetBusy(false);
    }
  }, []);

  const displayError = hotkeyError ?? hotkey.error;
  const hotkeyParts = hotkeyFromLabel(hotkey.shortcut).keys;
  const tauri = isTauriRuntime();

  return (
    <div>
      <PageHeader
        title="Settings"
        description="Preferensi audio, preset EQ+DSP, dan pintasan global."
      />

      {loading ? (
        <p className="mb-4 text-sm text-slate-400">Memuat pengaturan…</p>
      ) : null}

      <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,280px),1fr))] gap-4">
        <Card title="Audio" icon={<AudioLines size={16} />}>
          <Select
            label="Sample rate input"
            value={String(settings.sampleRate)}
            options={sampleRateOptions}
            hint="Berlaku saat stream input dibuka atau perangkat disambungkan ulang."
            onChange={(value) =>
              void persistSettings({ ...settings, sampleRate: Number(value) })
            }
          />
          <div className="mt-3">
            <Select
              label="Ukuran buffer input"
              value={String(settings.bufferSize)}
              options={bufferSizeOptions}
              hint="Buffer lebih kecil menurunkan latensi tetapi lebih membebani CPU."
              onChange={(value) =>
                void persistSettings({ ...settings, bufferSize: Number(value) })
              }
            />
          </div>
          {settingsError ? (
            <p role="alert" className="mt-3 text-xs leading-5 text-amber-300">
              {settingsError}
            </p>
          ) : null}
        </Card>

        <Card title="Virtual Mic Output" icon={<Cable size={16} />}>
          <Toggle
            label="Kirim ke Virtual Mic"
            description="Jalur output terpisah untuk Discord, Zoom, atau OBS."
            checked={virtualMicEnabled}
            onChange={onVirtualMicEnabledChange}
            disabled={!virtualMicEnabled && virtualMicOutputId === ""}
          />
          <div className="mt-2">
            <Select
              label="Perangkat target"
              value={virtualMicOutputId}
              options={[
                ...(virtualMicOutputId === ""
                  ? [{ value: "", label: "Pilih perangkat kabel virtual…" }]
                  : []),
                ...outputs.map((output) => ({
                  value: output.id,
                  label: output.isVirtual
                    ? `${output.name} (virtual)`
                    : output.name,
                })),
              ]}
              onChange={onVirtualMicOutputChange}
              disabled={outputs.length === 0}
            />
          </div>
          <p className="mt-2 text-[11px] leading-5 text-slate-500">
            Windows: VB-CABLE (CABLE Input/Output) · macOS: BlackHole · Linux:
            virtual sink PipeWire/PulseAudio.
          </p>
        </Card>

        <Card title="Preset EQ + DSP" icon={<SlidersHorizontal size={16} />}>
          {presets.length === 0 ? (
            <p className="py-2 text-sm text-slate-400">Belum ada preset.</p>
          ) : (
            <ul className="space-y-2">
              {presets.map((preset) => (
                <li
                  key={preset.id}
                  className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-white/10 bg-[#11141a] px-3 py-2"
                >
                  <span className="min-w-0 truncate text-sm text-slate-100">
                    {preset.name}
                  </span>
                  <div className="inline-flex items-center gap-1">
                    <button
                      type="button"
                      onClick={() => void loadPreset(preset)}
                      disabled={presetBusy}
                      className="rounded-md border border-white/10 px-2 py-1 text-xs text-slate-300 transition-colors hover:border-white/20 hover:bg-white/5 hover:text-slate-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent disabled:cursor-not-allowed disabled:opacity-50"
                    >
                      Muat
                    </button>
                    <button
                      type="button"
                      title="Ganti nama"
                      onClick={() => void renamePreset(preset)}
                      disabled={presetBusy}
                      className="rounded-md border border-white/10 p-1 text-slate-300 transition-colors hover:border-white/20 hover:bg-white/5 hover:text-slate-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent disabled:cursor-not-allowed disabled:opacity-50"
                    >
                      <Pencil size={12} aria-hidden="true" />
                      <span className="sr-only">Ganti nama {preset.name}</span>
                    </button>
                    <button
                      type="button"
                      title="Hapus"
                      onClick={() => void removePreset(preset)}
                      disabled={presetBusy}
                      className="rounded-md border border-red-400/20 p-1 text-red-300 transition-colors hover:border-red-400/40 hover:bg-red-400/10 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent disabled:cursor-not-allowed disabled:opacity-50"
                    >
                      <Trash2 size={12} aria-hidden="true" />
                      <span className="sr-only">Hapus {preset.name}</span>
                    </button>
                  </div>
                </li>
              ))}
            </ul>
          )}

          <div className="mt-3 flex flex-wrap items-end gap-2">
            <div className="min-w-0 flex-1">
              <label
                htmlFor="preset-name"
                className="mb-1 block text-xs font-medium text-slate-400"
              >
                Nama preset baru
              </label>
              <input
                id="preset-name"
                value={presetName}
                onChange={(event) => setPresetName(event.currentTarget.value)}
                placeholder="Misal: Podcast hangat"
                className="w-full rounded-lg border border-white/10 bg-[#11141a] px-3 py-2 text-sm text-slate-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent"
              />
            </div>
            <button
              type="button"
              onClick={() => void saveCurrentPreset()}
              disabled={!tauri || presetBusy}
              className="inline-flex items-center gap-1.5 rounded-lg bg-accent px-3 py-2 text-sm font-medium text-white transition-colors hover:bg-accent/90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent disabled:cursor-not-allowed disabled:opacity-50"
            >
              <Save size={14} aria-hidden="true" />
              Simpan saat ini
            </button>
          </div>
          <p className="mt-2 text-[11px] leading-5 text-slate-500">
            Preset menyimpan pengaturan EQ dan efek dinamis (termasuk RNNoise).
            Memuat preset langsung menerapkannya ke audio.
          </p>
          {presetWarning ? (
            <p className="mt-2 text-xs leading-5 text-amber-300">
              {presetWarning}
            </p>
          ) : null}
          {presetError ? (
            <p role="alert" className="mt-2 text-xs leading-5 text-amber-300">
              {presetError}
            </p>
          ) : null}
        </Card>

        <Card title="Pintasan" icon={<Keyboard size={16} />}>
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
            dukungan pintasan global bergantung pada compositor sehingga mungkin
            tidak berfungsi.
          </p>
        </Card>

        <Card title="Tentang" icon={<Mic size={16} />}>
          <p className="flex items-center gap-2 text-sm font-medium text-slate-100">
            <Settings size={14} aria-hidden="true" />
            {APP_NAME}
          </p>
          <p className="mt-0.5 text-xs text-slate-400">Versi {APP_VERSION}</p>
          <p className="mt-3 text-xs leading-5 text-slate-400">
            Pengaturan aplikasi disimpan secara atomik di folder konfigurasi
            sistem. Perubahan sample rate dan buffer input diterapkan saat
            stream input berikutnya dibuka.
          </p>
        </Card>
      </div>
    </div>
  );
}
