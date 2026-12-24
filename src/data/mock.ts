import type {
  AudioDeviceInfo,
  EqBand,
  EqPreset,
  EffectsParams,
  Hotkey,
  NavItem,
  Recording,
  SelectOption,
} from "../types";

export const APP_NAME = "OpenMic Studio";
export const APP_VERSION = "0.1.0";

export const MUTE_HOTKEY: Hotkey = {
  keys: ["Ctrl", "Shift", "M"],
  key: "m",
  label: "Ctrl+Shift+M",
};

export const NAV_ITEMS: NavItem[] = [
  { id: "control", label: "Control" },
  { id: "equalizer", label: "Equalizer" },
  { id: "effects", label: "Effects" },
  { id: "recorder", label: "Recorder" },
  { id: "library", label: "Library" },
  { id: "settings", label: "Settings" },
];

export const MOCK_INPUT_DEVICES: AudioDeviceInfo[] = [
  {
    id: "mic-usb",
    name: "USB Studio Mic",
    isDefault: true,
    sampleRates: [48000, 44100],
    channels: 2,
  },
  {
    id: "mic-headset",
    name: "Headset Analog",
    isDefault: false,
    sampleRates: [44100, 48000],
    channels: 1,
  },
  {
    id: "mic-virtual",
    name: "Virtual Cable Input",
    isDefault: false,
    sampleRates: [48000],
    channels: 2,
  },
];

export const MOCK_OUTPUT_DEVICES: AudioDeviceInfo[] = [
  {
    id: "out-speakers",
    name: "Speakers (Realtek Audio)",
    isDefault: true,
    sampleRates: [48000, 44100],
    channels: 2,
  },
  {
    id: "out-headphones",
    name: "Headphones (USB Audio)",
    isDefault: false,
    sampleRates: [48000],
    channels: 2,
  },
];

export const AUDIO_CHAIN = [
  "Gain",
  "HPF",
  "RNNoise",
  "Gate",
  "EQ",
  "Compressor",
  "Limiter",
];

export const CONTROL_DEFAULTS = {
  gainDb: 0,
  monitorVolumePercent: 80,
};

export const EQ_BANDS: EqBand[] = [
  { id: "low", label: "Rendah", frequency: 80, gain: 0 },
  { id: "low-mid", label: "Rendah-tengah", frequency: 250, gain: 0 },
  { id: "mid", label: "Tengah", frequency: 1000, gain: 0 },
  { id: "high-mid", label: "Tinggi-tengah", frequency: 4000, gain: 0 },
  { id: "high", label: "Tinggi", frequency: 10000, gain: 0 },
];

export const EQ_PRESETS: EqPreset[] = [
  { value: "flat", label: "Flat", gains: [0, 0, 0, 0, 0] },
  { value: "voice", label: "Vokal", gains: [-2, 1, 3, 2, 1] },
  { value: "podcast", label: "Podcast", gains: [-3, 0, 2, 3, 1] },
  { value: "music", label: "Musik", gains: [2, 1, 0, 1, 2] },
];

export const EQ_DEFAULT_PRESET = "flat";
export const EQ_CUSTOM_VALUE = "custom";
export const EQ_CUSTOM_LABEL = "Kustom";
export const EQ_GAIN_RANGE = { min: -12, max: 12, step: 0.5 };

export const EFFECT_DEFAULTS: EffectsParams = {
  hpfEnabled: true,
  hpfFrequency: 80,
  gateEnabled: false,
  gateThreshold: -45,
  gateAttack: 5,
  gateRelease: 100,
  compressorEnabled: false,
  compressorThreshold: -18,
  compressorRatio: 3,
  compressorAttack: 10,
  compressorRelease: 100,
  compressorMakeup: 0,
  limiterEnabled: true,
  limiterCeiling: -1,
};

export const RECORDER_FORMATS: SelectOption[] = [
  { value: "wav24", label: "WAV 24-bit" },
  { value: "wav16", label: "WAV 16-bit" },
  { value: "flac", label: "FLAC" },
];

export const RECORDER_DEFAULT_FORMAT = "wav24";
export const RECORDING_FOLDER = "Musik/OpenMic Studio";

export const RECORDING_FILTER_OPTIONS: SelectOption[] = [
  { value: "all", label: "Semua format" },
  { value: "wav", label: "WAV" },
  { value: "flac", label: "FLAC" },
];

export const MOCK_RECORDINGS: Recording[] = [
  {
    id: "rec-01",
    name: "Podcast episode 12",
    createdAt: "24 Des 2026, 09.15",
    duration: "32:08",
    format: "wav",
    sizeMb: 95.4,
  },
  {
    id: "rec-02",
    name: "Voice over promo",
    createdAt: "23 Des 2026, 20.42",
    duration: "01:24",
    format: "flac",
    sizeMb: 4.8,
  },
  {
    id: "rec-03",
    name: "Take vokal - chorus",
    createdAt: "22 Des 2026, 14.03",
    duration: "03:51",
    format: "wav",
    sizeMb: 11.2,
  },
  {
    id: "rec-04",
    name: "Catatan rapat mingguan",
    createdAt: "21 Des 2026, 10.30",
    duration: "18:47",
    format: "flac",
    sizeMb: 26.5,
  },
];

export const LANGUAGE_OPTIONS: SelectOption[] = [
  { value: "id", label: "Bahasa Indonesia" },
  { value: "en", label: "English" },
];

export const BUFFER_SIZE_OPTIONS: SelectOption[] = [
  { value: "128", label: "128 sampel" },
  { value: "256", label: "256 sampel" },
  { value: "512", label: "512 sampel" },
];

export const SETTINGS_DEFAULTS = {
  language: "id",
  bufferSize: "256",
  launchAtLogin: false,
  notifications: true,
};
