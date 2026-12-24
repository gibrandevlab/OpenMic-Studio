import { useCallback, useEffect, useState } from "react";
import { TriangleAlert } from "lucide-react";
import { Sidebar } from "./components/Sidebar";
import { StatusBar } from "./components/StatusBar";
import { TopBar } from "./components/TopBar";
import {
  MOCK_INPUT_DEVICES,
  MOCK_LEVEL_DB,
  MUTE_HOTKEY,
} from "./data/mock";
import { pickSampleRate } from "./lib/audio";
import { isTauriRuntime, listDevices, onDevicesChanged } from "./lib/tauri";
import { ControlPage } from "./pages/ControlPage";
import { EffectsPage } from "./pages/EffectsPage";
import { EqualizerPage } from "./pages/EqualizerPage";
import { LibraryPage } from "./pages/LibraryPage";
import { RecorderPage } from "./pages/RecorderPage";
import { SettingsPage } from "./pages/SettingsPage";
import type { AudioDeviceInfo, DeviceLists, TabId } from "./types";

function selectInitialDevice(inputs: AudioDeviceInfo[]): string {
  return inputs.find((device) => device.isDefault)?.id ?? inputs[0]?.id ?? "";
}

function toErrorMessage(error: unknown): string {
  if (typeof error === "string") {
    return error;
  }
  if (error instanceof Error) {
    return error.message;
  }
  return "Gagal memuat perangkat audio.";
}

function App() {
  const [activeTab, setActiveTab] = useState<TabId>("control");
  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [selectedDeviceId, setSelectedDeviceId] = useState("");
  const [lastKnownDevice, setLastKnownDevice] =
    useState<AudioDeviceInfo | null>(null);
  const [deviceError, setDeviceError] = useState<string | null>(null);
  const [devicesLoading, setDevicesLoading] = useState(true);
  const [muted, setMuted] = useState(false);

  const applyDeviceLists = useCallback((lists: DeviceLists) => {
    setDevices(lists.inputs);
    setDeviceError(null);
    // Pilihan yang sedang terputus dipertahankan agar bisa tersambung lagi
    // saat perangkat dengan ID yang sama muncul kembali.
    setSelectedDeviceId((previous) =>
      previous === "" ? selectInitialDevice(lists.inputs) : previous,
    );
  }, []);

  useEffect(() => {
    if (!isTauriRuntime()) {
      applyDeviceLists({ inputs: MOCK_INPUT_DEVICES, outputs: [] });
      setDevicesLoading(false);
      return;
    }

    let disposed = false;
    let unlisten: (() => void) | undefined;

    const boot = async () => {
      try {
        const stop = await onDevicesChanged((lists) => {
          if (!disposed) {
            applyDeviceLists(lists);
          }
        });
        if (disposed) {
          stop();
        } else {
          unlisten = stop;
        }
      } catch (error) {
        if (!disposed) {
          setDeviceError(toErrorMessage(error));
        }
      }

      try {
        const lists = await listDevices();
        if (!disposed) {
          applyDeviceLists(lists);
        }
      } catch (error) {
        if (!disposed) {
          setDeviceError(toErrorMessage(error));
        }
      } finally {
        if (!disposed) {
          setDevicesLoading(false);
        }
      }
    };

    void boot();

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [applyDeviceLists]);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (
        event.ctrlKey &&
        event.shiftKey &&
        event.key.toLowerCase() === MUTE_HOTKEY.key
      ) {
        event.preventDefault();
        setMuted((previous) => !previous);
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, []);

  const selectedDevice = devices.find(
    (device) => device.id === selectedDeviceId,
  );
  const connected = selectedDevice !== undefined;

  useEffect(() => {
    if (selectedDevice) {
      setLastKnownDevice(selectedDevice);
    }
  }, [selectedDevice]);

  const activeDevice = selectedDevice ?? lastKnownDevice ?? undefined;
  const deviceStatus =
    devicesLoading && devices.length === 0
      ? "loading"
      : connected
        ? "connected"
        : selectedDeviceId !== ""
          ? "disconnected"
          : "empty";
  const levelDb = muted ? Number.NEGATIVE_INFINITY : MOCK_LEVEL_DB.processed;

  const handleRefresh = useCallback(() => {
    if (!isTauriRuntime()) {
      applyDeviceLists({ inputs: MOCK_INPUT_DEVICES, outputs: [] });
      return;
    }
    setDevicesLoading(true);
    listDevices()
      .then((lists) => applyDeviceLists(lists))
      .catch((error) => setDeviceError(toErrorMessage(error)))
      .finally(() => setDevicesLoading(false));
  }, [applyDeviceLists]);

  return (
    <div className="flex h-screen flex-col overflow-hidden bg-canvas text-slate-100">
      <TopBar
        devices={devices}
        selectedDeviceId={selectedDeviceId}
        selectedDeviceName={activeDevice?.name}
        deviceStatus={deviceStatus}
        onDeviceChange={setSelectedDeviceId}
        onRefresh={handleRefresh}
        onOpenSettings={() => setActiveTab("settings")}
        activeTab={activeTab}
      />

      {deviceError ? (
        <div
          role="alert"
          className="flex shrink-0 items-start gap-2 border-b border-red-400/20 bg-red-400/10 px-4 py-2 text-xs text-red-200"
        >
          <TriangleAlert size={14} aria-hidden="true" className="mt-0.5 shrink-0" />
          <span>{deviceError}</span>
        </div>
      ) : null}

      <div className="flex min-h-0 flex-1 overflow-hidden">
        <Sidebar activeTab={activeTab} onTabChange={setActiveTab} />

        <main className="min-h-0 min-w-0 flex-1 overflow-y-auto overflow-x-hidden p-4">
          <div className="mx-auto w-full max-w-6xl">
            <div hidden={activeTab !== "control"}>
              <ControlPage
                device={activeDevice}
                connected={connected}
                muted={muted}
                onMutedChange={setMuted}
              />
            </div>
            <div hidden={activeTab !== "equalizer"}>
              <EqualizerPage />
            </div>
            <div hidden={activeTab !== "effects"}>
              <EffectsPage />
            </div>
            <div hidden={activeTab !== "recorder"}>
              <RecorderPage />
            </div>
            <div hidden={activeTab !== "library"}>
              <LibraryPage />
            </div>
            <div hidden={activeTab !== "settings"}>
              <SettingsPage />
            </div>
          </div>
        </main>
      </div>

      <StatusBar
        levelDb={levelDb}
        sampleRate={pickSampleRate(activeDevice?.sampleRates ?? [])}
        channels={activeDevice?.channels ?? 2}
        muted={muted}
        hotkey={MUTE_HOTKEY}
      />
    </div>
  );
}

export default App;
