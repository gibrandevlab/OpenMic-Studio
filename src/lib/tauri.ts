import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AudioState,
  DeviceLists,
  EffectsParams,
  MeterPayload,
  MonitorStatus,
} from "../types";

/** Event dari backend saat daftar perangkat audio berubah. */
export const DEVICES_CHANGED_EVENT = "devices-changed";

/** Event level meter dari backend (±30 FPS). */
export const METER_EVENT = "meter";

/** Event status monitor dari backend. */
export const MONITOR_STATUS_EVENT = "monitor-status";

/** True bila kode berjalan di dalam WebView Tauri, bukan browser biasa. */
export function isTauriRuntime(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

export function listDevices(): Promise<DeviceLists> {
  return invoke<DeviceLists>("list_devices");
}

export function onDevicesChanged(
  handler: (lists: DeviceLists) => void,
): Promise<UnlistenFn> {
  return listen<DeviceLists>(DEVICES_CHANGED_EVENT, (event) => {
    handler(event.payload);
  });
}

/** Mulai stream input untuk perangkat ini dan pengiriman event `meter`. */
export function startMeter(deviceId: string): Promise<void> {
  return invoke<void>("start_meter", { deviceId });
}

/** Hentikan stream input dan pengiriman event `meter`. */
export function stopMeter(): Promise<void> {
  return invoke<void>("stop_meter");
}

export function onMeter(
  handler: (payload: MeterPayload) => void,
): Promise<UnlistenFn> {
  return listen<MeterPayload>(METER_EVENT, (event) => {
    handler(event.payload);
  });
}

/** Atur gain -24..+24 dB; mengembalikan nilai yang dipakai backend. */
export function setGain(gainDb: number): Promise<number> {
  return invoke<number>("set_gain", { gainDb });
}

/** Mute/unmute monitor dan rekaman. */
export function setMute(muted: boolean): Promise<void> {
  return invoke<void>("set_mute", { muted });
}

/** Nyalakan/matikan monitoring. */
export function setMonitorEnabled(enabled: boolean): Promise<void> {
  return invoke<void>("set_monitor_enabled", { enabled });
}

/** Pilih perangkat output monitor. */
export function setMonitorDevice(deviceId: string): Promise<void> {
  return invoke<void>("set_monitor_device", { deviceId });
}

/** Atur volume monitor 0–100%; mengembalikan nilai yang dipakai backend. */
export function setMonitorVolume(volumePercent: number): Promise<number> {
  return invoke<number>("set_monitor_volume", { volumePercent });
}

/** Baca ringkasan state audio di backend. */
export function getAudioState(): Promise<AudioState> {
  return invoke<AudioState>("get_audio_state");
}

/** Baca parameter efek dinamis dari backend. */
export function getEffects(): Promise<EffectsParams> {
  return invoke<EffectsParams>("get_effects");
}

/** Atur parameter efek dinamis; mengembalikan nilai yang di-clamp backend. */
export function setEffects(params: EffectsParams): Promise<EffectsParams> {
  return invoke<EffectsParams>("set_effects", { params });
}

export function onMonitorStatus(
  handler: (payload: MonitorStatus) => void,
): Promise<UnlistenFn> {
  return listen<MonitorStatus>(MONITOR_STATUS_EVENT, (event) => {
    handler(event.payload);
  });
}
