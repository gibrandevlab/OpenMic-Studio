import { Mic, RefreshCw, Settings } from "lucide-react";
import { Select } from "./ui/Select";
import { APP_NAME } from "../data/mock";
import type { MicDevice, TabId } from "../types";

interface TopBarProps {
  devices: MicDevice[];
  selectedDeviceId: string;
  onDeviceChange: (id: string) => void;
  onRefresh: () => void;
  onOpenSettings: () => void;
  activeTab: TabId;
}

export function TopBar({
  devices,
  selectedDeviceId,
  onDeviceChange,
  onRefresh,
  onOpenSettings,
  activeTab,
}: TopBarProps) {
  const deviceOptions = devices.map((device) => ({
    value: device.id,
    label: device.available ? device.name : `${device.name} (offline)`,
  }));
  const selectedDevice = devices.find(
    (device) => device.id === selectedDeviceId,
  );
  const connected = selectedDevice?.available === true;

  return (
    <header className="flex h-14 shrink-0 items-center gap-3 border-b border-white/10 bg-card px-4">
      <div className="flex shrink-0 items-center gap-2.5">
        <span
          className="flex h-8 w-8 items-center justify-center rounded-lg bg-accent/15 text-accent"
          aria-hidden="true"
        >
          <Mic size={18} />
        </span>
        <span className="text-sm font-semibold tracking-tight text-slate-100">
          {APP_NAME}
        </span>
      </div>

      <div className="ml-auto flex min-w-0 items-center gap-2">
        <Select
          label="Mikrofon"
          hideLabel
          size="sm"
          value={selectedDeviceId}
          options={deviceOptions}
          onChange={onDeviceChange}
          className="w-40 min-w-0 sm:w-52"
        />

        <button
          type="button"
          onClick={onRefresh}
          aria-label="Segarkan daftar mikrofon"
          title="Segarkan daftar mikrofon"
          className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-white/10 text-slate-300 transition-colors hover:border-white/20 hover:bg-white/5 hover:text-slate-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent active:rotate-180"
        >
          <RefreshCw size={16} aria-hidden="true" />
        </button>

        <span
          role="status"
          className={`inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-full border px-2.5 py-1 text-xs font-medium ${
            connected
              ? "border-emerald-400/20 bg-emerald-400/10 text-emerald-300"
              : "border-white/10 bg-white/5 text-slate-400"
          }`}
        >
          <span
            aria-hidden="true"
            className={`h-1.5 w-1.5 rounded-full ${
              connected ? "bg-emerald-400" : "bg-slate-500"
            }`}
          />
          {connected ? "Terhubung" : "Tidak tersambung"}
        </span>

        <button
          type="button"
          onClick={onOpenSettings}
          aria-label="Buka pengaturan"
          title="Buka pengaturan"
          aria-current={activeTab === "settings" ? "page" : undefined}
          className={`inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent ${
            activeTab === "settings"
              ? "border-accent/40 bg-accent/15 text-accent"
              : "border-white/10 text-slate-300 hover:border-white/20 hover:bg-white/5 hover:text-slate-100"
          }`}
        >
          <Settings size={16} aria-hidden="true" />
        </button>
      </div>
    </header>
  );
}
