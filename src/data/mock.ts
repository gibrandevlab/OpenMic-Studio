import type {
  AudioDeviceInfo,
  EffectsParams,
  Hotkey,
  NavItem,
  SelectOption,
} from "../types";

export const APP_NAME = "OpenMic Studio";
export const APP_VERSION = "0.2.0";

export const MUTE_HOTKEY: Hotkey = {
  keys: ["Ctrl", "Shift", "M"],
  key: "m",
  label: "Ctrl+Shift+M",
};

export const NAV_ITEMS: NavItem[] = [
  { id: "control", label: "Control" },
  { id: "equalizer", label: "Equalizer" },
  { id: "effects", label: "Effects" },
  { id: "voice", label: "Voice" },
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
    bufferSizes: [128, 256, 512],
  },
  {
    id: "mic-headset",
    name: "Headset Analog",
    isDefault: false,
    sampleRates: [44100, 48000],
    channels: 1,
    bufferSizes: [128, 256, 512],
  },
  {
    id: "mic-virtual",
    name: "Virtual Cable Input",
    isDefault: false,
    sampleRates: [48000],
    channels: 2,
    bufferSizes: [256, 512, 1024],
  },
];

export const MOCK_OUTPUT_DEVICES: AudioDeviceInfo[] = [
  {
    id: "out-speakers",
    name: "Speakers (Realtek Audio)",
    isDefault: true,
    sampleRates: [48000, 44100],
    channels: 2,
    bufferSizes: [128, 256, 512],
  },
  {
    id: "out-headphones",
    name: "Headphones (USB Audio)",
    isDefault: false,
    sampleRates: [48000],
    channels: 2,
    bufferSizes: [128, 256],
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

export const EFFECT_DEFAULTS: EffectsParams = {
  hpfEnabled: true,
  hpfFrequency: 80,
  rnnoiseEnabled: false,
  rnnoiseMix: 100,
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

export const RECORDING_SAMPLE_RATE_OPTIONS: SelectOption[] = [
  { value: "44100", label: "44,1 kHz" },
  { value: "48000", label: "48 kHz" },
];

export const RECORDING_BIT_DEPTH_OPTIONS: SelectOption[] = [
  { value: "16", label: "16-bit" },
  { value: "24", label: "24-bit" },
];

export const RECORDING_SOURCE_OPTIONS: SelectOption[] = [
  { value: "processed", label: "Processed (setelah rantai efek)" },
  { value: "raw", label: "Raw (sebelum gain)" },
];

/** Preset platform untuk normalisasi LUFS saat export. */
export const EXPORT_LUFS_PRESETS: SelectOption[] = [
  { value: "-16", label: "Podcast (−16 LUFS)" },
  { value: "-14", label: "YouTube (−14 LUFS)" },
  { value: "-18", label: "Broadcast-lembut (−18 LUFS)" },
];

export const EXPORT_SAMPLE_RATE_OPTIONS: SelectOption[] = [
  { value: "44100", label: "44,1 kHz" },
  { value: "48000", label: "48 kHz" },
  { value: "96000", label: "96 kHz" },
];
