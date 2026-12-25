import { useCallback, useEffect, useRef, useState } from "react";
import { TriangleAlert } from "lucide-react";
import { Sidebar } from "./components/Sidebar";
import { StatusBar } from "./components/StatusBar";
import { StudioMicStage } from "./components/StudioMicStage";
import { TopBar } from "./components/TopBar";
import {
  CONTROL_DEFAULTS,
  MOCK_INPUT_DEVICES,
  MOCK_OUTPUT_DEVICES,
  MUTE_HOTKEY,
} from "./data/mock";
import { pickSampleRate } from "./lib/audio";
import { hotkeyFromLabel, matchesHotkeyLabel } from "./lib/hotkey";
import {
  getHotkeyStatus,
  isTauriRuntime,
  listDevices,
  onDevicesChanged,
  onMeter,
  onMuteChanged,
  onMonitorStatus,
  setGain,
  setMonitorDevice,
  setMonitorEnabled,
  setMonitorVolume,
  setMute,
  setMuteHotkey,
  setVirtualMicDevice,
  setVirtualMicEnabled,
  startMeter,
  stopMeter,
} from "./lib/tauri";
import { ControlPage } from "./pages/ControlPage";
import { EffectsPage } from "./pages/EffectsPage";
import { EqualizerPage } from "./pages/EqualizerPage";
import { LibraryPage } from "./pages/LibraryPage";
import { RecorderPage } from "./pages/RecorderPage";
import { SettingsPage } from "./pages/SettingsPage";
import { VoiceChangerPage } from "./pages/VoiceChangerPage";
import type {
  AudioDeviceInfo,
  DeviceLists,
  HotkeyStatus,
  MeterPayload,
  MonitorStatus,
  TabId,
} from "./types";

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
  const [outputs, setOutputs] = useState<AudioDeviceInfo[]>([]);
  const [selectedDeviceId, setSelectedDeviceId] = useState("");
  const [selectedOutputId, setSelectedOutputId] = useState("");
  const [lastKnownDevice, setLastKnownDevice] =
    useState<AudioDeviceInfo | null>(null);
  const [deviceError, setDeviceError] = useState<string | null>(null);
  const [meterError, setMeterError] = useState<string | null>(null);
  const [devicesLoading, setDevicesLoading] = useState(true);
  const [muted, setMuted] = useState(false);
  const [hotkey, setHotkey] = useState<HotkeyStatus>({
    shortcut: MUTE_HOTKEY.label,
    registered: false,
    error: null,
  });
  const [meter, setMeter] = useState<MeterPayload | null>(null);
  const [gainDb, setGainDb] = useState(CONTROL_DEFAULTS.gainDb);
  const [monitorEnabled, setMonitorEnabledState] = useState(false);
  const [monitorVolume, setMonitorVolumeState] = useState(
    CONTROL_DEFAULTS.monitorVolumePercent,
  );
  const [monitorStatus, setMonitorStatus] = useState<MonitorStatus | null>(
    null,
  );
  const [virtualMicEnabled, setVirtualMicEnabledState] = useState(false);
  const [virtualMicOutputId, setVirtualMicOutputId] = useState("");
  const meterQueue = useRef<Promise<void>>(Promise.resolve());
  const monitorQueue = useRef<Promise<void>>(Promise.resolve());
  const virtualMicQueue = useRef<Promise<void>>(Promise.resolve());

  // Operasi start/stop meter dijalankan berurutan agar start device baru tidak
  // mendahului stop device lama.
  const enqueueMeterOp = useCallback((operation: () => Promise<void>) => {
    meterQueue.current = meterQueue.current.then(operation).catch(() => {});
  }, []);

  // Perintah monitor (enable/output) dijalankan berurutan agar perubahan
  // cepat tidak membuat backend memakai perangkat yang salah.
  const enqueueMonitorOp = useCallback((operation: () => Promise<void>) => {
    monitorQueue.current = monitorQueue.current.then(operation).catch(() => {});
  }, []);

  const enqueueVirtualMicOp = useCallback((operation: () => Promise<void>) => {
    virtualMicQueue.current = virtualMicQueue.current
      .then(operation)
      .catch(() => {});
  }, []);

  const applyDeviceLists = useCallback((lists: DeviceLists) => {
    setDevices(lists.inputs);
    setOutputs(lists.outputs);
    setDeviceError(null);
    // Pilihan yang sedang terputus dipertahankan agar bisa tersambung lagi
    // saat perangkat dengan ID yang sama muncul kembali.
    setSelectedDeviceId((previous) =>
      previous === "" ? selectInitialDevice(lists.inputs) : previous,
    );
    setSelectedOutputId((previous) =>
      previous === "" ? selectInitialDevice(lists.outputs) : previous,
    );
    setVirtualMicOutputId((previous) => {
      if (previous !== "") {
        return previous;
      }
      return lists.outputs.find((device) => device.isVirtual)?.id ?? "";
    });
  }, []);

  useEffect(() => {
    if (!isTauriRuntime()) {
      applyDeviceLists({
        inputs: MOCK_INPUT_DEVICES,
        outputs: MOCK_OUTPUT_DEVICES,
      });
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
      // Di Tauri, pintasan global backend yang menangani bila terdaftar.
      if (isTauriRuntime() && hotkey.registered) {
        return;
      }
      if (!matchesHotkeyLabel(event, hotkey.shortcut)) {
        return;
      }
      event.preventDefault();
      setMuted((previous) => !previous);
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [hotkey.registered, hotkey.shortcut]);

  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }
    let disposed = false;
    getHotkeyStatus()
      .then((status) => {
        if (!disposed) {
          setHotkey(status);
        }
      })
      .catch((error) => {
        if (!disposed) {
          setHotkey((previous) => ({
            ...previous,
            error: toErrorMessage(error),
          }));
        }
      });
    return () => {
      disposed = true;
    };
  }, []);

  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }
    let disposed = false;
    let unlisten: (() => void) | undefined;

    onMuteChanged((nextMuted) => {
      if (!disposed) {
        setMuted(nextMuted);
      }
    })
      .then((stop) => {
        if (disposed) {
          stop();
        } else {
          unlisten = stop;
        }
      })
      .catch((error) => {
        if (!disposed) {
          setMeterError(toErrorMessage(error));
        }
      });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  const handleHotkeyChange = useCallback(async (shortcut: string) => {
    if (!isTauriRuntime()) {
      setHotkey({ shortcut, registered: false, error: null });
      return;
    }
    const status = await setMuteHotkey(shortcut);
    setHotkey(status);
    if (status.error) {
      throw new Error(status.error);
    }
  }, []);

  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }
    let disposed = false;
    let unlisten: (() => void) | undefined;

    onMeter((payload) => {
      if (!disposed) {
        setMeter(payload);
      }
    })
      .then((stop) => {
        if (disposed) {
          stop();
        } else {
          unlisten = stop;
        }
      })
      .catch((error) => {
        if (!disposed) {
          setMeterError(toErrorMessage(error));
        }
      });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }
    let disposed = false;
    let unlisten: (() => void) | undefined;

    onMonitorStatus((payload) => {
      if (disposed) {
        return;
      }
      if (payload.error) {
        setMeterError(payload.error);
        setMonitorEnabledState(false);
        setMonitorStatus(null);
      } else if (payload.active) {
        setMonitorStatus(payload);
      }
    })
      .then((stop) => {
        if (disposed) {
          stop();
        } else {
          unlisten = stop;
        }
      })
      .catch((error) => {
        if (!disposed) {
          setMeterError(toErrorMessage(error));
        }
      });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  // Sinkronkan parameter atomik ke backend. Nilai yang dikembalikan backend
  // (hasil clamp) dipakai agar UI dan engine tetap sama.
  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }
    let cancelled = false;
    setGain(gainDb)
      .then((applied) => {
        if (!cancelled && Number.isFinite(applied) && applied !== gainDb) {
          setGainDb(applied);
        }
      })
      .catch((error) => {
        if (!cancelled) {
          setMeterError(toErrorMessage(error));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [gainDb]);

  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }
    setMute(muted).catch((error) => {
      setMeterError(toErrorMessage(error));
    });
  }, [muted]);

  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }
    let cancelled = false;
    setMonitorVolume(monitorVolume)
      .then((applied) => {
        if (
          !cancelled &&
          Number.isFinite(applied) &&
          applied !== monitorVolume
        ) {
          setMonitorVolumeState(applied);
        }
      })
      .catch((error) => {
        if (!cancelled) {
          setMeterError(toErrorMessage(error));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [monitorVolume]);

  useEffect(() => {
    if (!isTauriRuntime() || selectedOutputId === "") {
      return;
    }
    let cancelled = false;
    enqueueMonitorOp(async () => {
      try {
        await setMonitorDevice(selectedOutputId);
      } catch (error) {
        if (!cancelled) {
          setMeterError(toErrorMessage(error));
          setMonitorEnabledState(false);
          setMonitorStatus(null);
        }
      }
    });
    return () => {
      cancelled = true;
    };
  }, [selectedOutputId, enqueueMonitorOp]);

  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }
    let cancelled = false;
    enqueueMonitorOp(async () => {
      try {
        await setMonitorEnabled(monitorEnabled);
      } catch (error) {
        if (!cancelled) {
          setMeterError(toErrorMessage(error));
          setMonitorEnabledState(false);
          setMonitorStatus(null);
        }
      }
    });
    return () => {
      cancelled = true;
    };
  }, [monitorEnabled, enqueueMonitorOp]);

  useEffect(() => {
    if (!isTauriRuntime() || virtualMicOutputId === "") {
      return;
    }
    let cancelled = false;
    enqueueVirtualMicOp(async () => {
      try {
        await setVirtualMicDevice(virtualMicOutputId);
      } catch (error) {
        if (!cancelled) {
          setMeterError(toErrorMessage(error));
          setVirtualMicEnabledState(false);
        }
      }
    });
    return () => {
      cancelled = true;
    };
  }, [virtualMicOutputId, enqueueVirtualMicOp]);

  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }
    let cancelled = false;
    enqueueVirtualMicOp(async () => {
      try {
        await setVirtualMicEnabled(virtualMicEnabled);
      } catch (error) {
        if (!cancelled) {
          setMeterError(toErrorMessage(error));
          setVirtualMicEnabledState(false);
        }
      }
    });
    return () => {
      cancelled = true;
    };
  }, [virtualMicEnabled, enqueueVirtualMicOp]);

  const selectedDevice = devices.find(
    (device) => device.id === selectedDeviceId,
  );
  const connected = selectedDevice !== undefined;

  useEffect(() => {
    if (selectedDevice) {
      setLastKnownDevice(selectedDevice);
    }
  }, [selectedDevice]);

  useEffect(() => {
    if (!isTauriRuntime()) {
      setMeter(null);
      return;
    }
    if (!connected || selectedDeviceId === "") {
      setMeter(null);
      setMeterError(null);
      setMonitorStatus(null);
      enqueueMeterOp(() => stopMeter());
      return;
    }

    let cancelled = false;
    setMeter(null);
    setMeterError(null);
    setMonitorStatus(null);
    enqueueMeterOp(async () => {
      try {
        await startMeter(selectedDeviceId);
      } catch (error) {
        if (!cancelled) {
          setMeterError(toErrorMessage(error));
          // Backend mematikan niat monitor bila pemulihannya gagal.
          setMonitorEnabledState(false);
          setMonitorStatus(null);
        }
      }
    });

    return () => {
      cancelled = true;
      setMeter(null);
      enqueueMeterOp(() => stopMeter());
    };
  }, [connected, selectedDeviceId, enqueueMeterOp]);

  const activeDevice = selectedDevice ?? lastKnownDevice ?? undefined;
  const deviceStatus =
    devicesLoading && devices.length === 0
      ? "loading"
      : connected
        ? "connected"
        : selectedDeviceId !== ""
          ? "disconnected"
          : "empty";
  const handleRefresh = useCallback(() => {
    if (!isTauriRuntime()) {
      applyDeviceLists({
        inputs: MOCK_INPUT_DEVICES,
        outputs: MOCK_OUTPUT_DEVICES,
      });
      return;
    }
    setDevicesLoading(true);
    listDevices()
      .then((lists) => applyDeviceLists(lists))
      .catch((error) => setDeviceError(toErrorMessage(error)))
      .finally(() => setDevicesLoading(false));
  }, [applyDeviceLists]);

  const handleMonitorEnabledChange = useCallback((enabled: boolean) => {
    setMeterError(null);
    if (!enabled) {
      setMonitorStatus(null);
    }
    setMonitorEnabledState(enabled);
  }, []);

  const handleMonitorOutputChange = useCallback((deviceId: string) => {
    setMonitorStatus(null);
    setSelectedOutputId(deviceId);
  }, []);

  const handleVirtualMicEnabledChange = useCallback((enabled: boolean) => {
    setMeterError(null);
    setVirtualMicEnabledState(enabled);
  }, []);

  const handleVirtualMicOutputChange = useCallback((deviceId: string) => {
    setMeterError(null);
    setVirtualMicOutputId(deviceId);
  }, []);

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

      {meterError ? (
        <div
          role="alert"
          className="flex shrink-0 items-start gap-2 border-b border-amber-400/20 bg-amber-400/10 px-4 py-2 text-xs text-amber-200"
        >
          <TriangleAlert size={14} aria-hidden="true" className="mt-0.5 shrink-0" />
          <span>{meterError}</span>
        </div>
      ) : null}

      <div className="flex min-h-0 flex-1 gap-4 overflow-hidden px-4 py-3">
        <StudioMicStage
          deviceName={activeDevice?.name}
          connected={connected}
          muted={muted}
          meter={meter}
          onMutedChange={setMuted}
        />

        <div className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden rounded-2xl border border-white/10 bg-card/90 shadow-2xl">
          <Sidebar activeTab={activeTab} onTabChange={setActiveTab} />

          <main className="min-h-0 min-w-0 flex-1 overflow-y-auto overflow-x-hidden p-5">
            <div className="mx-auto w-full max-w-5xl">
            <div hidden={activeTab !== "control"}>
              <ControlPage
                device={activeDevice}
                connected={connected}
                muted={muted}
                meter={meter}
                onMutedChange={setMuted}
                gainDb={gainDb}
                onGainChange={setGainDb}
                outputs={outputs}
                monitorEnabled={monitorEnabled}
                onMonitorEnabledChange={handleMonitorEnabledChange}
                monitorOutputId={selectedOutputId}
                onMonitorOutputChange={handleMonitorOutputChange}
                monitorVolume={monitorVolume}
                onMonitorVolumeChange={setMonitorVolumeState}
                monitorStatus={monitorStatus}
                virtualMicEnabled={virtualMicEnabled}
                onVirtualMicEnabledChange={handleVirtualMicEnabledChange}
                virtualMicOutputId={virtualMicOutputId}
                onVirtualMicOutputChange={handleVirtualMicOutputChange}
              />
            </div>
            <div hidden={activeTab !== "equalizer"}>
              <EqualizerPage />
            </div>
            <div hidden={activeTab !== "effects"}>
              <EffectsPage />
            </div>
            <div hidden={activeTab !== "voice"}>
              <VoiceChangerPage />
            </div>
            <div hidden={activeTab !== "recorder"}>
              <RecorderPage />
            </div>
            <div hidden={activeTab !== "library"}>
              <LibraryPage />
            </div>
            <div hidden={activeTab !== "settings"}>
              <SettingsPage
                hotkey={hotkey}
                onHotkeyChange={handleHotkeyChange}
                device={activeDevice}
                outputs={outputs}
                virtualMicEnabled={virtualMicEnabled}
                onVirtualMicEnabledChange={handleVirtualMicEnabledChange}
                virtualMicOutputId={virtualMicOutputId}
                onVirtualMicOutputChange={handleVirtualMicOutputChange}
              />
            </div>
            </div>
          </main>
        </div>
      </div>

      <StatusBar
        levelDb={meter?.rmsDb ?? null}
        sampleRate={pickSampleRate(activeDevice?.sampleRates ?? [])}
        channels={activeDevice?.channels ?? 2}
        clipping={meter?.clipping ?? false}
        muted={muted}
        hotkey={hotkeyFromLabel(hotkey.shortcut)}
      />
    </div>
  );
}

export default App;
