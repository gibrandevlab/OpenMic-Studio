import { useEffect, useState } from "react";
import { Sidebar } from "./components/Sidebar";
import { StatusBar } from "./components/StatusBar";
import { TopBar } from "./components/TopBar";
import {
  DEFAULT_DEVICE_ID,
  MOCK_DEVICES,
  MOCK_LEVEL_DB,
  MUTE_HOTKEY,
} from "./data/mock";
import { ControlPage } from "./pages/ControlPage";
import { EffectsPage } from "./pages/EffectsPage";
import { EqualizerPage } from "./pages/EqualizerPage";
import { LibraryPage } from "./pages/LibraryPage";
import { RecorderPage } from "./pages/RecorderPage";
import { SettingsPage } from "./pages/SettingsPage";
import type { MicDevice, TabId } from "./types";

function cloneDevices(): MicDevice[] {
  return MOCK_DEVICES.map((device) => ({ ...device }));
}

function App() {
  const [activeTab, setActiveTab] = useState<TabId>("control");
  const [devices, setDevices] = useState<MicDevice[]>(cloneDevices);
  const [selectedDeviceId, setSelectedDeviceId] = useState(DEFAULT_DEVICE_ID);
  const [muted, setMuted] = useState(false);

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

  const selectedDevice =
    devices.find((device) => device.id === selectedDeviceId) ?? devices[0];
  const levelDb = muted ? Number.NEGATIVE_INFINITY : MOCK_LEVEL_DB.processed;

  const handleRefresh = () => {
    setDevices(cloneDevices());
  };

  return (
    <div className="flex h-screen flex-col overflow-hidden bg-canvas text-slate-100">
      <TopBar
        devices={devices}
        selectedDeviceId={selectedDeviceId}
        onDeviceChange={setSelectedDeviceId}
        onRefresh={handleRefresh}
        onOpenSettings={() => setActiveTab("settings")}
        activeTab={activeTab}
      />

      <div className="flex min-h-0 flex-1 overflow-hidden">
        <Sidebar activeTab={activeTab} onTabChange={setActiveTab} />

        <main className="min-h-0 min-w-0 flex-1 overflow-y-auto overflow-x-hidden p-4">
          <div className="mx-auto w-full max-w-6xl">
            <div hidden={activeTab !== "control"}>
              <ControlPage
                device={selectedDevice}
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
        sampleRate={selectedDevice?.sampleRate ?? 48000}
        channels={selectedDevice?.channels ?? 2}
        muted={muted}
        hotkey={MUTE_HOTKEY}
      />
    </div>
  );
}

export default App;
