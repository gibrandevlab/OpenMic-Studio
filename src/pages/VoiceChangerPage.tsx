import { useCallback, useEffect, useState } from "react";
import {
  CheckCircle2,
  Download,
  Loader2,
  RefreshCw,
  Sparkles,
  Terminal,
  Trash2,
  TriangleAlert,
} from "lucide-react";
import { PageHeader } from "../components/PageHeader";
import { Card } from "../components/ui/Card";
import { Slider } from "../components/ui/Slider";
import { Toggle } from "../components/ui/Toggle";
import {
  checkPythonEnv,
  deleteVoiceModel,
  downloadVoiceModel,
  getVoiceChangerState,
  installVoiceEngine,
  isTauriRuntime,
  listVoiceModels,
  setVoiceChangerEnabled,
  setVoiceChangerModel,
  setVoiceChangerPitch,
} from "../lib/tauri";
import type {
  PythonEnvStatus,
  VoiceChangerState,
  VoiceModelInfo,
} from "../types";

const MOCK_MODELS: VoiceModelInfo[] = [
  {
    id: "howatto",
    name: "Howatto (ほわっと)",
    fileName: "V2-AISO-HOWATTO.pth",
    description: "Suara lembut, hangat, dan santai (RVC v2).",
    sizeMb: 55.1,
    downloadUrl:
      "https://huggingface.co/aa444rt/RVC_V2_models_5_japanese_womens/resolve/main/V2-AISO-HOWATTO.pth",
    downloaded: false,
    localPath: null,
  },
  {
    id: "kakkoii",
    name: "Kakkoii (かっこいい)",
    fileName: "V2-AISO-KAKKOII.pth",
    description: "Suara tegas, rendah-sedang, dan keren (RVC v2).",
    sizeMb: 55.1,
    downloadUrl:
      "https://huggingface.co/aa444rt/RVC_V2_models_5_japanese_womens/resolve/main/V2-AISO-KAKKOII.pth",
    downloaded: false,
    localPath: null,
  },
  {
    id: "sarasara",
    name: "Sarasara (さらさら)",
    fileName: "V2-AISO-SARASARA.pth",
    description: "Suara ringan, halus, dan natural (RVC v2).",
    sizeMb: 55.1,
    downloadUrl:
      "https://huggingface.co/aa444rt/RVC_V2_models_5_japanese_womens/resolve/main/V2-AISO-SARASARA.pth",
    downloaded: false,
    localPath: null,
  },
  {
    id: "sittori",
    name: "Sittori (しっとり)",
    fileName: "V2-AISO-SITTORI.pth",
    description: "Suara tenang, matang, dan lembut (RVC v2).",
    sizeMb: 55.1,
    downloadUrl:
      "https://huggingface.co/aa444rt/RVC_V2_models_5_japanese_womens/resolve/main/V2-AISO-SITTORI.pth",
    downloaded: false,
    localPath: null,
  },
  {
    id: "syakitto",
    name: "Syakitto (しゃきっと)",
    fileName: "V2-AISO-SYAKITTO.pth",
    description: "Suara cerah, jelas, dan energik (RVC v2).",
    sizeMb: 55.1,
    downloadUrl:
      "https://huggingface.co/aa444rt/RVC_V2_models_5_japanese_womens/resolve/main/V2-AISO-SYAKITTO.pth",
    downloaded: false,
    localPath: null,
  },
];

function toErrorMessage(error: unknown): string {
  if (typeof error === "string") {
    return error;
  }
  if (error instanceof Error) {
    return error.message;
  }
  return "Terjadi kesalahan pada Voice Changer.";
}

export function VoiceChangerPage() {
  const [state, setState] = useState<VoiceChangerState>({
    enabled: false,
    selectedModelId: "howatto",
    pitchSemitones: 0,
    indexRate: 0,
    sidecarReady: false,
    status: "Nonaktif",
    modelsDir: "",
    error: null,
  });
  const [models, setModels] = useState<VoiceModelInfo[]>(MOCK_MODELS);
  const [pythonEnv, setPythonEnv] = useState<PythonEnvStatus | null>(null);
  const [busyModelId, setBusyModelId] = useState<string | null>(null);
  const [installingEngine, setInstallingEngine] = useState(false);
  const [toggling, setToggling] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const loadAll = useCallback(async () => {
    if (!isTauriRuntime()) {
      setPythonEnv({
        available: false,
        executable: null,
        version: null,
        message: "Mode preview browser (tidak terhubung ke backend Tauri).",
      });
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const [nextState, nextModels, nextPython] = await Promise.all([
        getVoiceChangerState(),
        listVoiceModels(),
        checkPythonEnv(),
      ]);
      setState(nextState);
      setModels(nextModels);
      setPythonEnv(nextPython);
    } catch (err) {
      setError(toErrorMessage(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  const handleToggleEnabled = async (enabled: boolean) => {
    setError(null);
    if (!isTauriRuntime()) {
      setState((prev) => ({
        ...prev,
        enabled,
        status: enabled ? "Aktif (simulasi UI)" : "Nonaktif",
      }));
      return;
    }
    setToggling(true);
    try {
      const next = await setVoiceChangerEnabled(enabled);
      setState(next);
      if (next.error) {
        setError(next.error);
      }
    } catch (err) {
      setError(toErrorMessage(err));
    } finally {
      setToggling(false);
    }
  };

  const handleSelectModel = async (modelId: string) => {
    setError(null);
    if (!isTauriRuntime()) {
      setState((prev) => ({ ...prev, selectedModelId: modelId }));
      return;
    }
    try {
      const next = await setVoiceChangerModel(modelId);
      setState(next);
      if (next.error) {
        setError(next.error);
      }
    } catch (err) {
      setError(toErrorMessage(err));
    }
  };

  const handlePitchChange = async (pitchSemitones: number) => {
    setState((prev) => ({ ...prev, pitchSemitones }));
    if (!isTauriRuntime()) {
      return;
    }
    try {
      const next = await setVoiceChangerPitch(pitchSemitones);
      setState(next);
    } catch (err) {
      setError(toErrorMessage(err));
    }
  };

  const handleDownload = async (modelId: string) => {
    if (!isTauriRuntime()) {
      setError("Unduhan model hanya tersedia di aplikasi desktop Tauri.");
      return;
    }
    setBusyModelId(modelId);
    setError(null);
    try {
      const updated = await downloadVoiceModel(modelId);
      setModels((prev) =>
        prev.map((model) => (model.id === modelId ? updated : model)),
      );
    } catch (err) {
      setError(toErrorMessage(err));
    } finally {
      setBusyModelId(null);
    }
  };

  const handleDelete = async (modelId: string) => {
    if (!isTauriRuntime()) {
      return;
    }
    setBusyModelId(modelId);
    setError(null);
    try {
      const updatedList = await deleteVoiceModel(modelId);
      setModels(updatedList);
      const nextState = await getVoiceChangerState();
      setState(nextState);
    } catch (err) {
      setError(toErrorMessage(err));
    } finally {
      setBusyModelId(null);
    }
  };

  const handleInstallEngine = async () => {
    if (!isTauriRuntime()) {
      setError("Pemasangan engine otomatis hanya tersedia di aplikasi desktop.");
      return;
    }
    setInstallingEngine(true);
    setError(null);
    try {
      const status = await installVoiceEngine();
      setPythonEnv(status);
    } catch (err) {
      setError(toErrorMessage(err));
    } finally {
      setInstallingEngine(false);
    }
  };

  const selectedModel = models.find((m) => m.id === state.selectedModelId);

  return (
    <div className="space-y-4">
      <PageHeader
        title="Voice Changer"
        description="Ubah karakter suara secara opsional lewat sidecar Python RVC v2 (model aa444rt/RVC_V2_models_5_japanese_womens)."
      />

      {error ? (
        <div
          role="alert"
          className="flex items-start gap-2 rounded-xl border border-amber-400/25 bg-amber-400/10 px-3.5 py-2.5 text-xs text-amber-200"
        >
          <TriangleAlert size={15} className="mt-0.5 shrink-0" />
          <span>{error}</span>
        </div>
      ) : null}

      <div className="grid gap-4 lg:grid-cols-2">
        <Card
          title="Status & Kontrol Utama"
          description="Saat OFF, audio tetap lewat jalur DSP Rust normal tanpa tambahan latensi."
          icon={<Sparkles size={16} />}
        >
          <Toggle
            label="Aktifkan Voice Changer"
            description={toggling ? "Memuat model RVC... (lihat terminal untuk progress)" : state.status}
            checked={state.enabled}
            disabled={toggling}
            onChange={(checked) => {
              void handleToggleEnabled(checked);
            }}
          />

          <div className="mt-4 border-t border-white/10 pt-3">
            <Slider
              label="Pitch Shift"
              value={state.pitchSemitones}
              min={-12}
              max={12}
              step={1}
              unit="st"
              description="Geser nada suara (-12 hingga +12 semitone). Umumnya +6 sampai +12 untuk suara pria ke wanita."
              onChange={(value) => {
                void handlePitchChange(value);
              }}
            />
          </div>

          <div className="mt-3 flex items-center justify-between rounded-lg border border-white/10 bg-black/20 px-3 py-2 text-xs text-slate-400">
            <span>Model terpilih</span>
            <span className="font-medium text-slate-200">
              {selectedModel ? selectedModel.name : "Belum dipilih"}
            </span>
          </div>
          <div className="mt-2 flex items-center justify-between rounded-lg border border-white/10 bg-black/20 px-3 py-2 text-xs text-slate-400">
            <span>Index Rate (rekomendasi repo)</span>
            <span className="font-mono text-slate-200">
              {state.indexRate.toFixed(1)}
            </span>
          </div>
        </Card>

        <Card
          title="Python Sidecar Environment"
          description="Opsi A menjalankan file .pth langsung lewat scripts/rvc_sidecar.py."
          icon={<Terminal size={16} />}
          action={
            <button
              type="button"
              onClick={() => {
                void loadAll();
              }}
              disabled={loading}
              className="inline-flex items-center gap-1.5 rounded-lg border border-white/10 bg-white/5 px-2.5 py-1.5 text-xs font-medium text-slate-200 transition-colors hover:bg-white/10 disabled:opacity-50"
            >
              <RefreshCw size={13} className={loading ? "animate-spin" : ""} />
              Cek Ulang
            </button>
          }
        >
          <div className="space-y-3 text-xs">
            <div className="flex items-center gap-2 rounded-lg border border-white/10 bg-black/20 px-3 py-2.5">
              {pythonEnv?.available ? (
                <CheckCircle2 size={15} className="shrink-0 text-emerald-400" />
              ) : (
                <TriangleAlert size={15} className="shrink-0 text-amber-400" />
              )}
              <div className="min-w-0">
                <p className="font-medium text-slate-200">
                  {pythonEnv?.available
                    ? `${pythonEnv.version ?? "Python"} (${pythonEnv.executable})`
                    : "Python belum siap"}
                </p>
                <p className="mt-0.5 text-slate-400">
                  {pythonEnv?.message ?? "Memeriksa environment Python..."}
                </p>
              </div>
            </div>

            <div className="rounded-lg border border-white/10 bg-black/30 p-3">
              <div className="flex items-center justify-between gap-3">
                <div className="min-w-0">
                  <p className="font-medium text-slate-300">
                    Pasang Engine Otomatis (venv lokal)
                  </p>
                  <p className="mt-0.5 text-[11px] text-slate-400">
                    Tidak perlu ketik pip manual. Menginstal PyTorch & RVC ke folder data aplikasi.
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => {
                    void handleInstallEngine();
                  }}
                  disabled={installingEngine}
                  className="inline-flex shrink-0 items-center gap-1.5 rounded-lg bg-accent px-3 py-1.5 text-xs font-medium text-white transition-opacity hover:opacity-90 disabled:opacity-50"
                >
                  {installingEngine ? (
                    <Loader2 size={13} className="animate-spin" />
                  ) : (
                    <Download size={13} />
                  )}
                  {installingEngine ? "Memasang..." : "Pasang Engine"}
                </button>
              </div>
            </div>

            {state.modelsDir ? (
              <p className="truncate text-[11px] text-slate-500">
                Folder model: <span className="font-mono">{state.modelsDir}</span>
              </p>
            ) : null}
          </div>
        </Card>
      </div>

      <Card
        title="Model Suara RVC v2 (aa444rt/RVC_V2_models_5_japanese_womens)"
        description="Diunduh on-demand (~55,1 MB per model) agar installer OpenMic Studio tetap ringan."
      >
        <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
          {models.map((model) => {
            const isSelected = state.selectedModelId === model.id;
            const isBusy = busyModelId === model.id;

            return (
              <div
                key={model.id}
                className={`flex flex-col justify-between rounded-xl border p-3.5 transition-colors ${
                  isSelected
                    ? "border-accent bg-accent/10"
                    : "border-white/10 bg-black/20 hover:border-white/20"
                }`}
              >
                <div>
                  <div className="flex items-start justify-between gap-2">
                    <h3 className="text-sm font-semibold text-slate-100">
                      {model.name}
                    </h3>
                    <span
                      className={`shrink-0 rounded-full px-2 py-0.5 text-[10px] font-medium ${
                        model.downloaded
                          ? "bg-emerald-400/15 text-emerald-300"
                          : "bg-white/10 text-slate-400"
                      }`}
                    >
                      {model.downloaded ? "Terunduh" : `${model.sizeMb} MB`}
                    </span>
                  </div>
                  <p className="mt-1 text-xs text-slate-400">
                    {model.description}
                  </p>
                  <p className="mt-1.5 truncate font-mono text-[10px] text-slate-500">
                    {model.fileName}
                  </p>
                </div>

                <div className="mt-3 flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => {
                      void handleSelectModel(model.id);
                    }}
                    className={`flex-1 rounded-lg px-2.5 py-1.5 text-xs font-medium transition-colors ${
                      isSelected
                        ? "bg-accent text-white"
                        : "border border-white/10 bg-white/5 text-slate-200 hover:bg-white/10"
                    }`}
                  >
                    {isSelected ? "Dipilih" : "Pilih"}
                  </button>

                  {model.downloaded ? (
                    <button
                      type="button"
                      onClick={() => {
                        void handleDelete(model.id);
                      }}
                      disabled={isBusy}
                      aria-label={`Hapus ${model.name}`}
                      className="inline-flex items-center justify-center rounded-lg border border-red-400/20 bg-red-400/10 p-1.5 text-red-300 transition-colors hover:bg-red-400/20 disabled:opacity-50"
                    >
                      {isBusy ? (
                        <Loader2 size={14} className="animate-spin" />
                      ) : (
                        <Trash2 size={14} />
                      )}
                    </button>
                  ) : (
                    <button
                      type="button"
                      onClick={() => {
                        void handleDownload(model.id);
                      }}
                      disabled={isBusy}
                      className="inline-flex items-center gap-1 rounded-lg border border-white/10 bg-white/5 px-2.5 py-1.5 text-xs font-medium text-slate-200 transition-colors hover:bg-white/10 disabled:opacity-50"
                    >
                      {isBusy ? (
                        <Loader2 size={13} className="animate-spin" />
                      ) : (
                        <Download size={13} />
                      )}
                      Unduh
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </Card>
    </div>
  );
}
