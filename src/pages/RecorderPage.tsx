import { useState } from "react";
import { CircleDot, FolderOpen, Square } from "lucide-react";
import { PageHeader } from "../components/PageHeader";
import { Card } from "../components/ui/Card";
import { Select } from "../components/ui/Select";
import { Toggle } from "../components/ui/Toggle";
import {
  RECORDER_DEFAULT_FORMAT,
  RECORDER_FORMATS,
  RECORDING_FOLDER,
} from "../data/mock";

export function RecorderPage() {
  const [format, setFormat] = useState(RECORDER_DEFAULT_FORMAT);
  const [monitor, setMonitor] = useState(true);
  const [recording, setRecording] = useState(false);

  return (
    <div>
      <PageHeader
        title="Recorder"
        description="Siapkan format dan kendalikan rekaman mikrofon."
      />

      <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,260px),1fr))] gap-4">
        <Card
          title="Perekam"
          description="Kontrol rekaman masih mock; belum ada berkas yang ditulis."
          icon={<CircleDot size={16} />}
        >
          <Select
            label="Format rekaman"
            value={format}
            options={RECORDER_FORMATS}
            onChange={setFormat}
          />

          <div className="mt-4 flex flex-wrap items-center justify-between gap-3">
            <p
              role="status"
              className="inline-flex items-center gap-2 text-sm text-slate-300"
            >
              <span
                aria-hidden="true"
                className={`h-2 w-2 rounded-full ${
                  recording ? "animate-pulse bg-red-400" : "bg-slate-500"
                }`}
              />
              {recording ? "Merekam..." : "Siap merekam"}
            </p>

            <button
              type="button"
              onClick={() => setRecording((previous) => !previous)}
              className={`inline-flex items-center gap-2 rounded-lg px-3 py-2 text-sm font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent focus-visible:ring-offset-2 focus-visible:ring-offset-card ${
                recording
                  ? "border border-amber-400/30 bg-amber-400/10 text-amber-200 hover:bg-amber-400/15"
                  : "bg-accent text-white hover:bg-accent/90"
              }`}
            >
              {recording ? (
                <Square size={14} aria-hidden="true" />
              ) : (
                <CircleDot size={14} aria-hidden="true" />
              )}
              {recording ? "Hentikan rekaman" : "Mulai rekaman"}
            </button>
          </div>
        </Card>

        <Card title="Keluaran" icon={<FolderOpen size={16} />}>
          <p className="text-xs text-slate-400">Folder penyimpanan</p>
          <p className="mt-1 break-all rounded-lg border border-white/10 bg-[#11141a] px-3 py-2 text-sm text-slate-200">
            {RECORDING_FOLDER}
          </p>
          <div className="mt-2">
            <Toggle
              label="Monitor saat merekam"
              description="Dengarkan input selama rekaman berlangsung."
              checked={monitor}
              onChange={setMonitor}
            />
          </div>
        </Card>
      </div>
    </div>
  );
}
