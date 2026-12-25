import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppSettings,
  AudioState,
  DeviceLists,
  EffectsParams,
  EqParams,
  ExportRequest,
  ExportResult,
  HotkeyStatus,
  MeterPayload,
  MonitorStatus,
  PresetsPayload,
  PythonEnvStatus,
  Recording,
  RecorderState,
  SavePresetInput,
  SettingsPayload,
  StartRecordingOptions,
  VoiceChangerState,
  VoiceModelInfo,
} from "../types";

/** Event dari backend saat daftar perangkat audio berubah. */
export const DEVICES_CHANGED_EVENT = "devices-changed";

/** Event level meter dari backend (±30 FPS). */
export const METER_EVENT = "meter";

/** Event status monitor dari backend. */
export const MONITOR_STATUS_EVENT = "monitor-status";

/** Event status mute dari backend (tray, pintasan global, atau command). */
export const MUTE_CHANGED_EVENT = "mute-changed";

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

/** Nyalakan/matikan pengiriman ke Virtual Mic Output. */
export function setVirtualMicEnabled(enabled: boolean): Promise<void> {
  return invoke<void>("set_virtual_mic_enabled", { enabled });
}

/** Pilih perangkat output Virtual Mic. */
export function setVirtualMicDevice(deviceId: string): Promise<void> {
  return invoke<void>("set_virtual_mic_device", { deviceId });
}

/** Linux: buat virtual sink + source "OpenMic Studio Mic" lewat pactl. */
export function createLinuxVirtualMic(): Promise<string> {
  return invoke<string>("create_linux_virtual_mic");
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

/** Baca parameter equalizer 8 band dari backend. */
export function getEq(): Promise<EqParams> {
  return invoke<EqParams>("get_eq");
}

/** Atur parameter equalizer 8 band; mengembalikan nilai yang di-clamp backend. */
export function setEq(params: EqParams): Promise<EqParams> {
  return invoke<EqParams>("set_eq", { params });
}

/** Baca status pintasan global mute dari backend. */
export function getHotkeyStatus(): Promise<HotkeyStatus> {
  return invoke<HotkeyStatus>("get_hotkey_status");
}

/** Ganti pintasan global mute; menolak bila bentrok dengan aplikasi lain. */
export function setMuteHotkey(shortcut: string): Promise<HotkeyStatus> {
  return invoke<HotkeyStatus>("set_mute_hotkey", { shortcut });
}

export function onMuteChanged(
  handler: (muted: boolean) => void,
): Promise<UnlistenFn> {
  return listen<boolean>(MUTE_CHANGED_EVENT, (event) => {
    handler(event.payload);
  });
}

export function onMonitorStatus(
  handler: (payload: MonitorStatus) => void,
): Promise<UnlistenFn> {
  return listen<MonitorStatus>(MONITOR_STATUS_EVENT, (event) => {
    handler(event.payload);
  });
}

/** Baca state perekam saat ini. */
export function getRecorderState(): Promise<RecorderState> {
  return invoke<RecorderState>("get_recorder_state");
}

/** Mulai merekam. */
export function startRecording(
  options: StartRecordingOptions,
): Promise<RecorderState> {
  return invoke<RecorderState>("start_recording", { options });
}

/** Jeda/lanjutkan rekaman. */
export function pauseRecording(paused: boolean): Promise<RecorderState> {
  return invoke<RecorderState>("pause_recording", { paused });
}

/** Hentikan dan finalisasi rekaman. */
export function stopRecording(): Promise<RecorderState> {
  return invoke<RecorderState>("stop_recording");
}

/** Daftar rekaman di folder rekaman. */
export function listRecordings(): Promise<Recording[]> {
  return invoke<Recording[]>("list_recordings");
}

/** Ganti nama rekaman. */
export function renameRecording(
  fileName: string,
  newName: string,
): Promise<Recording[]> {
  return invoke<Recording[]>("rename_recording", { fileName, newName });
}

/** Hapus rekaman. */
export function deleteRecording(fileName: string): Promise<Recording[]> {
  return invoke<Recording[]>("delete_recording", { fileName });
}

/** Export rekaman dengan normalisasi LUFS. */
export function exportRecording(request: ExportRequest): Promise<ExportResult> {
  return invoke<ExportResult>("export_recording", { request });
}

/** Apakah FFmpeg tersedia untuk MP3/FLAC. */
export function ffmpegAvailable(): Promise<boolean> {
  return invoke<boolean>("ffmpeg_available");
}

/** Baca konfigurasi aplikasi. */
export function getSettings(): Promise<SettingsPayload> {
  return invoke<SettingsPayload>("get_settings");
}

/** Simpan konfigurasi aplikasi. */
export function saveSettings(settings: AppSettings): Promise<SettingsPayload> {
  return invoke<SettingsPayload>("save_settings", { settings });
}

/** Baca daftar preset EQ+DSP. */
export function getPresets(): Promise<PresetsPayload> {
  return invoke<PresetsPayload>("get_presets");
}

/** Simpan/tambah preset EQ+DSP. */
export function savePreset(input: SavePresetInput): Promise<PresetsPayload> {
  return invoke<PresetsPayload>("save_preset", { input });
}

/** Hapus preset EQ+DSP. */
export function deletePreset(id: string): Promise<PresetsPayload> {
  return invoke<PresetsPayload>("delete_preset", { id });
}

/** Baca state Voice Changer (RVC v2 sidecar). */
export function getVoiceChangerState(): Promise<VoiceChangerState> {
  return invoke<VoiceChangerState>("get_voice_changer_state");
}

/** Daftar 5 model RVC v2 Jepang dari aa444rt/RVC_V2_models_5_japanese_womens. */
export function listVoiceModels(): Promise<VoiceModelInfo[]> {
  return invoke<VoiceModelInfo[]>("list_voice_models");
}

/** Cek ketersediaan Python untuk sidecar RVC v2. */
export function checkPythonEnv(): Promise<PythonEnvStatus> {
  return invoke<PythonEnvStatus>("check_python_env");
}

/** Pasang environment & dependensi Voice Changer secara otomatis ke venv lokal. */
export function installVoiceEngine(): Promise<PythonEnvStatus> {
  return invoke<PythonEnvStatus>("install_voice_engine");
}

/** Aktifkan atau nonaktifkan Voice Changer. */
export function setVoiceChangerEnabled(
  enabled: boolean,
): Promise<VoiceChangerState> {
  return invoke<VoiceChangerState>("set_voice_changer_enabled", { enabled });
}

/** Pilih model suara aktif. */
export function setVoiceChangerModel(
  modelId: string,
): Promise<VoiceChangerState> {
  return invoke<VoiceChangerState>("set_voice_changer_model", { modelId });
}

/** Atur pitch shift (-12..+12 semitone). */
export function setVoiceChangerPitch(
  pitchSemitones: number,
): Promise<VoiceChangerState> {
  return invoke<VoiceChangerState>("set_voice_changer_pitch", {
    pitchSemitones,
  });
}

/** Unduh model .pth dari Hugging Face secara on-demand. */
export function downloadVoiceModel(modelId: string): Promise<VoiceModelInfo> {
  return invoke<VoiceModelInfo>("download_voice_model", { modelId });
}

/** Hapus model .pth yang sudah diunduh. */
export function deleteVoiceModel(modelId: string): Promise<VoiceModelInfo[]> {
  return invoke<VoiceModelInfo[]>("delete_voice_model", { modelId });
}
