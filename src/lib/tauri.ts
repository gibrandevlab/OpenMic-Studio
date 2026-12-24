import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { DeviceLists, MeterPayload } from "../types";

/** Event dari backend saat daftar perangkat audio berubah. */
export const DEVICES_CHANGED_EVENT = "devices-changed";

/** Event level meter dari backend (±30 FPS). */
export const METER_EVENT = "meter";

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
