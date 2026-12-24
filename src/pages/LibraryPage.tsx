import { useCallback, useEffect, useMemo, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { Download, Library, Pencil, Play, RefreshCw, Trash2 } from "lucide-react";
import { PageHeader } from "../components/PageHeader";
import { Card } from "../components/ui/Card";
import { Select } from "../components/ui/Select";
import {
  EXPORT_LUFS_PRESETS,
  EXPORT_SAMPLE_RATE_OPTIONS,
  RECORDING_BIT_DEPTH_OPTIONS,
} from "../data/mock";
import {
  deleteRecording,
  exportRecording,
  ffmpegAvailable,
  isTauriRuntime,
  listRecordings,
  renameRecording,
} from "../lib/tauri";
import type { ExportFormat, ExportResult, Recording } from "../types";

function toErrorMessage(error: unknown): string {
  if (typeof error === "string") {
    return error;
  }
  if (error instanceof Error) {
    return error.message;
  }
  return "Terjadi kesalahan pada library.";
}

function formatDuration(ms: number): string {
  const totalSeconds = Math.max(0, Math.round(ms / 1000));
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;
  return `${minutes.toString().padStart(2, "0")}:${seconds
    .toString()
    .padStart(2, "0")}`;
}

function formatSize(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function LibraryPage() {
  const [recordings, setRecordings] = useState<Recording[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [playing, setPlaying] = useState<string | null>(null);
  const [ffmpeg, setFfmpeg] = useState(false);
  const tauri = isTauriRuntime();

  const [exportFile, setExportFile] = useState("");
  const [format, setFormat] = useState<ExportFormat>("wav");
  const [sampleRate, setSampleRate] = useState("48000");
  const [targetLufs, setTargetLufs] = useState("-16");
  const [bitDepth, setBitDepth] = useState("24");
  const [exporting, setExporting] = useState(false);
  const [exportResult, setExportResult] = useState<ExportResult | null>(null);
  const [exportError, setExportError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    if (!isTauriRuntime()) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const list = await listRecordings();
      setRecordings(list);
      setExportFile((previous) =>
        list.some((item) => item.fileName === previous)
          ? previous
          : (list[0]?.fileName ?? ""),
      );
    } catch (reason) {
      setError(toErrorMessage(reason));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
    if (!isTauriRuntime()) {
      return;
    }
    ffmpegAvailable()
      .then((available) => setFfmpeg(available))
      .catch(() => setFfmpeg(false));
  }, [refresh]);

  const formatOptions = useMemo(
    () => [
      { value: "wav", label: "WAV" },
      { value: "mp3", label: ffmpeg ? "MP3 (FFmpeg)" : "MP3 — butuh FFmpeg" },
      { value: "flac", label: ffmpeg ? "FLAC (FFmpeg)" : "FLAC — butuh FFmpeg" },
    ],
    [ffmpeg],
  );

  const recordingOptions = useMemo(
    () =>
      recordings.map((item) => ({
        value: item.fileName,
        label: item.name,
      })),
    [recordings],
  );

  const handleRename = useCallback(
    async (recording: Recording) => {
      const nextName = window.prompt("Nama baru rekaman:", recording.name);
      if (nextName === null || nextName.trim() === "" || nextName === recording.name) {
        return;
      }
      try {
        const list = await renameRecording(recording.fileName, nextName.trim());
        setRecordings(list);
        setExportFile((previous) =>
          list.some((item) => item.fileName === previous)
            ? previous
            : (list[0]?.fileName ?? ""),
        );
        setError(null);
      } catch (reason) {
        setError(toErrorMessage(reason));
      }
    },
    [],
  );

  const handleDelete = useCallback(async (recording: Recording) => {
    if (!window.confirm(`Hapus rekaman "${recording.name}"?`)) {
      return;
    }
    try {
      const list = await deleteRecording(recording.fileName);
      setRecordings(list);
      setPlaying((previous) => (previous === recording.fileName ? null : previous));
      setExportFile((previous) =>
        list.some((item) => item.fileName === previous)
          ? previous
          : (list[0]?.fileName ?? ""),
      );
      setError(null);
    } catch (reason) {
      setError(toErrorMessage(reason));
    }
  }, []);

  const handleExport = useCallback(async () => {
    if (!exportFile) {
      setExportError("Pilih rekaman terlebih dahulu.");
      return;
    }
    if (format !== "wav" && !ffmpeg) {
      setExportError("Format MP3/FLAC membutuhkan FFmpeg yang terpasang di sistem.");
      return;
    }
    setExporting(true);
    setExportError(null);
    setExportResult(null);
    try {
      const result = await exportRecording({
        fileName: exportFile,
        format,
        sampleRate: Number(sampleRate),
        targetLufs: Number(targetLufs),
        bitDepth: Number(bitDepth),
      });
      setExportResult(result);
      await refresh();
    } catch (reason) {
      setExportError(toErrorMessage(reason));
    } finally {
      setExporting(false);
    }
  }, [bitDepth, exportFile, ffmpeg, format, refresh, sampleRate, targetLufs]);

  return (
    <div>
      <PageHeader
        title="Library"
        description="Daftar rekaman tersimpan, pemutar audio, dan export dengan normalisasi LUFS."
      />

      {!tauri ? (
        <p
          role="status"
          className="mb-4 rounded-lg border border-amber-400/20 bg-amber-400/10 px-3 py-2 text-xs text-amber-200"
        >
          Library hanya berfungsi di aplikasi desktop Tauri.
        </p>
      ) : null}

      <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,320px),1fr))] gap-4">
        <Card
          title="Rekaman"
          description={
            loading
              ? "Memuat rekaman…"
              : `${recordings.length} rekaman di folder penyimpanan`
          }
          icon={<Library size={16} />}
          action={
            <button
              type="button"
              onClick={() => void refresh()}
              disabled={!tauri || loading}
              className="inline-flex items-center gap-1.5 rounded-lg border border-white/10 px-2.5 py-1.5 text-xs font-medium text-slate-300 transition-colors hover:border-white/20 hover:bg-white/5 hover:text-slate-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent disabled:cursor-not-allowed disabled:opacity-50"
            >
              <RefreshCw size={13} aria-hidden="true" />
              Muat ulang
            </button>
          }
        >
          {error ? (
            <p role="alert" className="mb-3 text-xs leading-5 text-amber-300">
              {error}
            </p>
          ) : null}

          {recordings.length === 0 ? (
            <p className="py-6 text-center text-sm text-slate-400">
              {loading
                ? "Memuat…"
                : "Belum ada rekaman. Rekam dari halaman Recorder."}
            </p>
          ) : (
            <table className="w-full border-collapse text-left text-sm">
              <caption className="sr-only">
                Daftar rekaman beserta durasi, format, dan ukuran berkas
              </caption>
              <thead>
                <tr className="text-xs text-slate-500">
                  <th scope="col" className="pb-2 pr-3 font-medium">
                    Nama
                  </th>
                  <th scope="col" className="pb-2 pr-3 font-medium">
                    Durasi
                  </th>
                  <th scope="col" className="pb-2 pr-3 font-medium">
                    Format
                  </th>
                  <th scope="col" className="pb-2 pr-3 text-right font-medium">
                    Ukuran
                  </th>
                  <th scope="col" className="pb-2 text-right font-medium">
                    Aksi
                  </th>
                </tr>
              </thead>
              <tbody>
                {recordings.map((recording) => (
                  <tr key={recording.fileName} className="border-t border-white/5">
                    <td className="max-w-[220px] py-2.5 pr-3">
                      <p className="truncate text-slate-100">{recording.name}</p>
                      <p className="truncate text-xs text-slate-500">
                        {new Date(recording.modifiedMs).toLocaleString("id-ID")}
                      </p>
                    </td>
                    <td className="py-2.5 pr-3 tabular-nums text-slate-300">
                      {formatDuration(recording.durationMs)}
                    </td>
                    <td className="py-2.5 pr-3 uppercase text-slate-400">
                      {recording.format}
                      <span className="ml-1 normal-case text-slate-500">
                        {recording.sampleRate / 1000} kHz · {recording.bitDepth}-bit
                      </span>
                    </td>
                    <td className="py-2.5 pr-3 text-right tabular-nums text-slate-300">
                      {formatSize(recording.sizeBytes)}
                    </td>
                    <td className="py-2.5 text-right">
                      <div className="inline-flex items-center gap-1">
                        <button
                          type="button"
                          title="Putar"
                          onClick={() =>
                            setPlaying((previous) =>
                              previous === recording.fileName
                                ? null
                                : recording.fileName,
                            )
                          }
                          className="rounded-md border border-white/10 p-1.5 text-slate-300 transition-colors hover:border-white/20 hover:bg-white/5 hover:text-slate-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent"
                        >
                          <Play size={13} aria-hidden="true" />
                          <span className="sr-only">Putar {recording.name}</span>
                        </button>
                        <button
                          type="button"
                          title="Ganti nama"
                          onClick={() => void handleRename(recording)}
                          className="rounded-md border border-white/10 p-1.5 text-slate-300 transition-colors hover:border-white/20 hover:bg-white/5 hover:text-slate-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent"
                        >
                          <Pencil size={13} aria-hidden="true" />
                          <span className="sr-only">Ganti nama {recording.name}</span>
                        </button>
                        <button
                          type="button"
                          title="Hapus"
                          onClick={() => void handleDelete(recording)}
                          className="rounded-md border border-red-400/20 p-1.5 text-red-300 transition-colors hover:border-red-400/40 hover:bg-red-400/10 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent"
                        >
                          <Trash2 size={13} aria-hidden="true" />
                          <span className="sr-only">Hapus {recording.name}</span>
                        </button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}

          {playing ? (
            <audio
              key={playing}
              controls
              autoPlay
              src={convertFileSrc(
                recordings.find((item) => item.fileName === playing)?.filePath ??
                  playing,
              )}
              className="mt-3 w-full"
            />
          ) : null}
        </Card>

        <Card
          title="Export"
          description="Normalisasi kenyaringan (LUFS) dan limiter, lalu tulis WAV/MP3/FLAC."
          icon={<Download size={16} />}
        >
          <div className="grid gap-3">
            <Select
              label="Rekaman"
              value={exportFile}
              options={recordingOptions}
              disabled={recordings.length === 0 || exporting}
              onChange={setExportFile}
            />
            <div className="grid gap-3 sm:grid-cols-2">
              <Select
                label="Format"
                value={format}
                options={formatOptions}
                disabled={exporting}
                onChange={(value) => setFormat(value as ExportFormat)}
              />
              <Select
                label="Sample rate"
                value={sampleRate}
                options={EXPORT_SAMPLE_RATE_OPTIONS}
                disabled={exporting}
                onChange={setSampleRate}
              />
            </div>
            <div className="grid gap-3 sm:grid-cols-2">
              <Select
                label="Target LUFS"
                value={targetLufs}
                options={EXPORT_LUFS_PRESETS}
                disabled={exporting}
                onChange={setTargetLufs}
              />
              <Select
                label="Kedalaman bit (WAV)"
                value={bitDepth}
                options={RECORDING_BIT_DEPTH_OPTIONS}
                disabled={exporting || format !== "wav"}
                onChange={setBitDepth}
              />
            </div>
            {!ffmpeg ? (
              <p className="text-[11px] leading-5 text-slate-500">
                MP3 dan FLAC membutuhkan FFmpeg di PATH. WAV selalu tersedia.
              </p>
            ) : null}
          </div>

          <button
            type="button"
            onClick={() => void handleExport()}
            disabled={!tauri || exporting || recordings.length === 0}
            className="mt-4 inline-flex items-center gap-2 rounded-lg bg-accent px-3 py-2 text-sm font-medium text-white transition-colors hover:bg-accent/90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent focus-visible:ring-offset-2 focus-visible:ring-offset-card disabled:cursor-not-allowed disabled:opacity-50"
          >
            <Download size={14} aria-hidden="true" />
            {exporting ? "Mengekspor…" : "Export"}
          </button>

          {exportError ? (
            <p role="alert" className="mt-3 text-xs leading-5 text-amber-300">
              {exportError}
            </p>
          ) : null}

          {exportResult ? (
            <div className="mt-4 rounded-lg border border-white/10 bg-[#11141a] px-3 py-3 text-xs leading-5 text-slate-300">
              <p className="break-all font-medium text-slate-100">
                {exportResult.filePath}
              </p>
              <p className="mt-1">
                LUFS {exportResult.lufsBefore.toFixed(1)} →{" "}
                {exportResult.lufsAfter.toFixed(1)} (target{" "}
                {exportResult.targetLufs.toFixed(1)}) · True peak{" "}
                {exportResult.truePeakDb.toFixed(1)} dBTP ·{" "}
                {exportResult.sampleRate / 1000} kHz {exportResult.format.toUpperCase()}
              </p>
              {exportResult.peakLimited ? (
                <p className="mt-1 text-amber-300">
                  Limiter aktif: puncak dibatasi untuk mencapai target.
                </p>
              ) : null}
              {exportResult.warning ? (
                <p className="mt-1 text-amber-300">{exportResult.warning}</p>
              ) : null}
            </div>
          ) : null}
        </Card>
      </div>
    </div>
  );
}
