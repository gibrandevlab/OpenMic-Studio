import { useCallback, useEffect, useState } from "react";
import { CircleDot, FolderOpen, Pause, Play, Square } from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import { PageHeader } from "../components/PageHeader";
import { Card } from "../components/ui/Card";
import { Select } from "../components/ui/Select";
import {
  RECORDING_BIT_DEPTH_OPTIONS,
  RECORDING_SAMPLE_RATE_OPTIONS,
  RECORDING_SOURCE_OPTIONS,
} from "../data/mock";
import {
  getRecorderState,
  getSettings,
  isTauriRuntime,
  pauseRecording,
  saveSettings,
  startRecording,
  stopRecording,
} from "../lib/tauri";
import type { AppSettings, RecorderState, RecordingSource } from "../types";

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

const IDLE_STATE: RecorderState = {
  recording: false,
  paused: false,
  fileName: null,
  filePath: null,
  elapsedMs: 0,
  samplesWritten: 0,
  droppedSamples: 0,
  sampleRate: 48000,
  bitDepth: 24,
  source: "processed",
  maxDurationSeconds: 3600,
  error: null,
};

function toErrorMessage(error: unknown): string {
  if (typeof error === "string") {
    return error;
  }
  if (error instanceof Error) {
    return error.message;
  }
  return "Terjadi kesalahan pada perekam.";
}

function formatDuration(ms: number): string {
  const totalSeconds = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  const pad = (value: number) => value.toString().padStart(2, "0");
  return hours > 0
    ? `${hours}:${pad(minutes)}:${pad(seconds)}`
    : `${pad(minutes)}:${pad(seconds)}`;
}

function formatClampedNumber(value: number, fallback: number): number {
  if (!Number.isFinite(value)) {
    return fallback;
  }
  return Math.min(14400, Math.max(5, Math.round(value)));
}

export function RecorderPage() {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [recorder, setRecorder] = useState<RecorderState>(IDLE_STATE);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const tauri = isTauriRuntime();

  useEffect(() => {
    if (!isTauriRuntime()) {
      setLoading(false);
      return;
    }
    let disposed = false;
    Promise.all([getSettings(), getRecorderState()])
      .then(([settingsPayload, state]) => {
        if (disposed) {
          return;
        }
        setSettings(settingsPayload.settings);
        setRecorder(state);
        if (settingsPayload.warning) {
          setError(settingsPayload.warning);
        }
      })
      .catch((reason) => {
        if (!disposed) {
          setError(toErrorMessage(reason));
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
    if (!tauri || !recorder.recording) {
      return;
    }
    let disposed = false;
    const timer = window.setInterval(() => {
      getRecorderState()
        .then((state) => {
          if (!disposed) {
            setRecorder(state);
            if (state.error) {
              setError(state.error);
            }
          }
        })
        .catch((reason) => {
          if (!disposed) {
            setError(toErrorMessage(reason));
          }
        });
    }, 250);
    return () => {
      disposed = true;
      window.clearInterval(timer);
    };
  }, [tauri, recorder.recording]);

  const persistSettings = useCallback(
    async (next: AppSettings) => {
      setSettings(next);
      if (!isTauriRuntime()) {
        return;
      }
      const payload = await saveSettings(next);
      setSettings(payload.settings);
      if (payload.warning) {
        setError(payload.warning);
      }
    },
    [],
  );

  const handlePickFolder = useCallback(async () => {
    setError(null);
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        defaultPath: settings.recordingDir || undefined,
      });
      if (typeof selected === "string" && selected !== settings.recordingDir) {
        await persistSettings({ ...settings, recordingDir: selected });
      }
    } catch (reason) {
      setError(toErrorMessage(reason));
    }
  }, [persistSettings, settings]);

  const handleStart = useCallback(async () => {
    if (!tauri) {
      setError("Perekam hanya tersedia di aplikasi desktop.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const payload = await saveSettings(settings);
      setSettings(payload.settings);
      if (payload.warning) {
        setError(payload.warning);
      }
      const state = await startRecording({
        sampleRate: payload.settings.recordingSampleRate,
        bitDepth: payload.settings.recordingBitDepth,
        source: payload.settings.recordingSource,
        maxDurationSeconds: payload.settings.recordingMaxSeconds,
      });
      setRecorder(state);
      if (state.error) {
        setError(state.error);
      }
    } catch (reason) {
      setError(toErrorMessage(reason));
    } finally {
      setBusy(false);
    }
  }, [settings, tauri]);

  const handleTogglePause = useCallback(async () => {
    setBusy(true);
    setError(null);
    try {
      const state = await pauseRecording(!recorder.paused);
      setRecorder(state);
      if (state.error) {
        setError(state.error);
      }
    } catch (reason) {
      setError(toErrorMessage(reason));
    } finally {
      setBusy(false);
    }
  }, [recorder.paused]);

  const handleStop = useCallback(async () => {
    setBusy(true);
    setError(null);
    try {
      const state = await stopRecording();
      setRecorder(state);
      if (state.error) {
        setError(state.error);
      }
    } catch (reason) {
      setError(toErrorMessage(reason));
    } finally {
      setBusy(false);
    }
  }, []);

  const statusLabel = recorder.recording
    ? recorder.paused
      ? "Dijeda"
      : "Merekam..."
    : "Siap merekam";

  return (
    <div>
      <PageHeader
        title="Recorder"
        description="Rekam mikrofon ke WAV dengan format, sumber sinyal, dan folder pilihan."
      />

      {!tauri ? (
        <p
          role="status"
          className="mb-4 rounded-lg border border-amber-400/20 bg-amber-400/10 px-3 py-2 text-xs text-amber-200"
        >
          Perekam hanya berfungsi di aplikasi desktop Tauri.
        </p>
      ) : null}

      {loading ? (
        <p className="mb-4 text-sm text-slate-400">Memuat pengaturan rekaman…</p>
      ) : null}

      <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,260px),1fr))] gap-4">
        <Card
          title="Perekam"
          description="Rekaman ditulis oleh backend ke berkas WAV dan difinalisasi saat dihentikan."
          icon={<CircleDot size={16} />}
        >
          <div className="grid gap-3 sm:grid-cols-2">
            <Select
              label="Sample rate rekaman"
              value={String(settings.recordingSampleRate)}
              options={RECORDING_SAMPLE_RATE_OPTIONS}
              disabled={recorder.recording}
              onChange={(value) =>
                void persistSettings({
                  ...settings,
                  recordingSampleRate: Number(value),
                }).catch((reason) => setError(toErrorMessage(reason)))
              }
            />
            <Select
              label="Kedalaman bit"
              value={String(settings.recordingBitDepth)}
              options={RECORDING_BIT_DEPTH_OPTIONS}
              disabled={recorder.recording}
              onChange={(value) =>
                void persistSettings({
                  ...settings,
                  recordingBitDepth: Number(value),
                }).catch((reason) => setError(toErrorMessage(reason)))
              }
            />
          </div>

          <div className="mt-3">
            <Select
              label="Sumber sinyal"
              value={settings.recordingSource}
              options={RECORDING_SOURCE_OPTIONS}
              disabled={recorder.recording}
              onChange={(value) =>
                void persistSettings({
                  ...settings,
                  recordingSource: value as RecordingSource,
                }).catch((reason) => setError(toErrorMessage(reason)))
              }
            />
          </div>

          <div className="mt-3">
            <label
              htmlFor="recording-max-seconds"
              className="mb-1 block text-xs font-medium text-slate-400"
            >
              Durasi maksimum (detik, 5–14400)
            </label>
            <input
              id="recording-max-seconds"
              type="number"
              min={5}
              max={14400}
              step={5}
              disabled={recorder.recording}
              value={settings.recordingMaxSeconds}
              onChange={(event) =>
                setSettings((previous) => ({
                  ...previous,
                  recordingMaxSeconds: formatClampedNumber(
                    Number(event.currentTarget.value),
                    previous.recordingMaxSeconds,
                  ),
                }))
              }
              onBlur={() =>
                void persistSettings(settings).catch((reason) =>
                  setError(toErrorMessage(reason)),
                )
              }
              className="w-full rounded-lg border border-white/10 bg-[#11141a] px-3 py-2 text-sm text-slate-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent disabled:cursor-not-allowed disabled:opacity-50"
            />
          </div>

          <div className="mt-4 rounded-lg border border-white/10 bg-[#11141a] px-3 py-3">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <p
                role="status"
                className="inline-flex items-center gap-2 text-sm text-slate-300"
              >
                <span
                  aria-hidden="true"
                  className={`h-2 w-2 rounded-full ${
                    recorder.recording
                      ? recorder.paused
                        ? "bg-amber-300"
                        : "animate-pulse bg-red-400"
                      : "bg-slate-500"
                  }`}
                />
                {statusLabel}
              </p>
              <p className="font-mono text-lg tabular-nums text-slate-100">
                {formatDuration(recorder.elapsedMs)}
              </p>
            </div>
            {recorder.droppedSamples > 0 ? (
              <p className="mt-2 text-xs text-amber-300">
                {recorder.droppedSamples.toLocaleString("id-ID")} sampel terlewat
                karena buffer penuh.
              </p>
            ) : null}
            {recorder.filePath ? (
              <p className="mt-2 break-all text-[11px] text-slate-400">
                Berkas: {recorder.filePath}
              </p>
            ) : null}
          </div>

          <div className="mt-4 flex flex-wrap items-center gap-2">
            {!recorder.recording ? (
              <button
                type="button"
                onClick={() => void handleStart()}
                disabled={!tauri || busy}
                className="inline-flex items-center gap-2 rounded-lg bg-accent px-3 py-2 text-sm font-medium text-white transition-colors hover:bg-accent/90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent focus-visible:ring-offset-2 focus-visible:ring-offset-card disabled:cursor-not-allowed disabled:opacity-50"
              >
                <CircleDot size={14} aria-hidden="true" />
                Mulai rekaman
              </button>
            ) : (
              <>
                <button
                  type="button"
                  onClick={() => void handleTogglePause()}
                  disabled={busy}
                  className="inline-flex items-center gap-2 rounded-lg border border-white/10 px-3 py-2 text-sm font-medium text-slate-200 transition-colors hover:border-white/20 hover:bg-white/5 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent disabled:cursor-not-allowed disabled:opacity-50"
                >
                  {recorder.paused ? (
                    <Play size={14} aria-hidden="true" />
                  ) : (
                    <Pause size={14} aria-hidden="true" />
                  )}
                  {recorder.paused ? "Lanjutkan" : "Jeda"}
                </button>
                <button
                  type="button"
                  onClick={() => void handleStop()}
                  disabled={busy}
                  className="inline-flex items-center gap-2 rounded-lg border border-amber-400/30 bg-amber-400/10 px-3 py-2 text-sm font-medium text-amber-200 transition-colors hover:bg-amber-400/15 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent disabled:cursor-not-allowed disabled:opacity-50"
                >
                  <Square size={14} aria-hidden="true" />
                  Hentikan rekaman
                </button>
              </>
            )}
          </div>

          {error ? (
            <p role="alert" className="mt-3 text-xs leading-5 text-amber-300">
              {error}
            </p>
          ) : null}
        </Card>

        <Card title="Keluaran" icon={<FolderOpen size={16} />}>
          <p className="text-xs text-slate-400">Folder penyimpanan</p>
          <p className="mt-1 break-all rounded-lg border border-white/10 bg-[#11141a] px-3 py-2 text-sm text-slate-200">
            {settings.recordingDir || "Folder Musik/OpenMic Studio bawaan sistem"}
          </p>
          <button
            type="button"
            onClick={() => void handlePickFolder()}
            disabled={!tauri || recorder.recording}
            className="mt-2 inline-flex items-center gap-1.5 rounded-lg border border-white/10 px-2.5 py-1.5 text-xs font-medium text-slate-300 transition-colors hover:border-white/20 hover:bg-white/5 hover:text-slate-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent disabled:cursor-not-allowed disabled:opacity-50"
          >
            <FolderOpen size={13} aria-hidden="true" />
            Pilih folder
          </button>
          <p className="mt-3 text-xs leading-5 text-slate-500">
            Rekaman disimpan sebagai WAV mono. Rekaman "Processed" melewati
            rantai efek (HPF, RNNoise, gate, EQ, compressor, limiter), sedangkan
            "Raw" diambil sebelum gain. Mute membungkam rekaman.
          </p>
        </Card>
      </div>
    </div>
  );
}
