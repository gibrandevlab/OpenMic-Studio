export type TabId =
  | "control"
  | "equalizer"
  | "effects"
  | "recorder"
  | "library"
  | "settings";

export interface SelectOption {
  value: string;
  label: string;
}

export interface AudioDeviceInfo {
  id: string;
  name: string;
  isDefault: boolean;
  sampleRates: number[];
  channels: number;
}

export interface DeviceLists {
  inputs: AudioDeviceInfo[];
  outputs: AudioDeviceInfo[];
}

/** Data level meter dari backend (event `meter`, ±30 FPS). */
export interface MeterPayload {
  peakDb: number;
  rmsDb: number;
  peakHoldDb: number;
  clipping: boolean;
}

/** Status monitor dari backend (event `monitor-status`). */
export interface MonitorStatus {
  active: boolean;
  /** Latensi antrean ring buffer + sampel resampler, dalam milidetik. */
  latencyMs: number;
  underrunFrames: number;
  droppedSamples: number;
  inputSampleRate: number;
  outputSampleRate: number;
  error: string | null;
}

/** Ringkasan state audio di backend. */
export interface AudioState {
  gainDb: number;
  muted: boolean;
  monitorEnabled: boolean;
  monitorDeviceId: string | null;
  monitorVolumePercent: number;
}

/** Parameter efek dinamis di backend (camelCase sesuai serde). */
export interface EffectsParams {
  hpfEnabled: boolean;
  hpfFrequency: number;
  gateEnabled: boolean;
  gateThreshold: number;
  gateAttack: number;
  gateRelease: number;
  compressorEnabled: boolean;
  compressorThreshold: number;
  compressorRatio: number;
  compressorAttack: number;
  compressorRelease: number;
  compressorMakeup: number;
  limiterEnabled: boolean;
  limiterCeiling: number;
}

export type EqFilterType = "peaking" | "lowShelf" | "highShelf";

/** Parameter satu band equalizer (camelCase sesuai serde). */
export interface EqBandParams {
  filterType: EqFilterType;
  frequency: number;
  gainDb: number;
  q: number;
}

/** Parameter equalizer 8 band di backend. */
export interface EqParams {
  enabled: boolean;
  bands: EqBandParams[];
}

/** Status pintasan global mute dari backend. */
export interface HotkeyStatus {
  shortcut: string;
  registered: boolean;
  error: string | null;
}

export interface NavItem {
  id: TabId;
  label: string;
}

export interface Hotkey {
  keys: string[];
  key: string;
  label: string;
}

export interface EqPreset {
  value: string;
  label: string;
  gains: number[];
}

export interface Recording {
  id: string;
  name: string;
  createdAt: string;
  duration: string;
  format: string;
  sizeMb: number;
}
