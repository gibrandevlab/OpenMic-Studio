export type TabId =
  | "control"
  | "equalizer"
  | "effects"
  | "voice"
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
  isVirtual?: boolean;
  sampleRates: number[];
  channels: number;
  bufferSizes: number[];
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
  virtualMicEnabled: boolean;
  virtualMicDeviceId: string | null;
}

/** Parameter efek dinamis di backend (camelCase sesuai serde). */
export interface EffectsParams {
  hpfEnabled: boolean;
  hpfFrequency: number;
  rnnoiseEnabled: boolean;
  rnnoiseMix: number;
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
  fileName: string;
  name: string;
  filePath: string;
  format: string;
  durationMs: number;
  sizeBytes: number;
  modifiedMs: number;
  sampleRate: number;
  channels: number;
  bitDepth: number;
}

export type RecordingSource = "processed" | "raw";

export interface RecorderState {
  recording: boolean;
  paused: boolean;
  fileName: string | null;
  filePath: string | null;
  elapsedMs: number;
  samplesWritten: number;
  droppedSamples: number;
  sampleRate: number;
  bitDepth: number;
  source: RecordingSource;
  maxDurationSeconds: number;
  error: string | null;
}

export interface StartRecordingOptions {
  sampleRate: number;
  bitDepth: number;
  source: RecordingSource;
  maxDurationSeconds: number;
}

export interface AppSettings {
  version: number;
  muteHotkey: string;
  sampleRate: number;
  bufferSize: number;
  recordingDir: string;
  recordingSampleRate: number;
  recordingBitDepth: number;
  recordingSource: RecordingSource;
  recordingMaxSeconds: number;
}

export interface SettingsPayload {
  settings: AppSettings;
  warning: string | null;
}

export interface Preset {
  id: string;
  name: string;
  eq: EqParams;
  effects: EffectsParams;
}

export interface PresetsPayload {
  presets: Preset[];
  warning: string | null;
}

export interface SavePresetInput {
  id: string | null;
  name: string;
  eq: EqParams;
  effects: EffectsParams;
}

export type ExportFormat = "wav" | "mp3" | "flac";

export interface ExportRequest {
  fileName: string;
  format: ExportFormat;
  sampleRate: number;
  targetLufs: number;
  bitDepth: number;
}

export interface ExportResult {
  filePath: string;
  fileName: string;
  lufsBefore: number;
  lufsAfter: number;
  truePeakDb: number;
  targetLufs: number;
  sampleRate: number;
  format: string;
  peakLimited: boolean;
  warning: string | null;
}

export interface VoiceModelInfo {
  id: string;
  name: string;
  fileName: string;
  description: string;
  sizeMb: number;
  downloadUrl: string;
  downloaded: boolean;
  localPath: string | null;
}

export interface VoiceChangerState {
  enabled: boolean;
  selectedModelId: string | null;
  pitchSemitones: number;
  indexRate: number;
  sidecarReady: boolean;
  status: string;
  modelsDir: string;
  error: string | null;
}

export interface PythonEnvStatus {
  available: boolean;
  executable: string | null;
  version: string | null;
  message: string;
}
