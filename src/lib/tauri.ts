import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { DeviceLists } from "../types";

/** Event dari backend saat daftar perangkat audio berubah. */
export const DEVICES_CHANGED_EVENT = "devices-changed";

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
