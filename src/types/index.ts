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

export interface NavItem {
  id: TabId;
  label: string;
}

export interface Hotkey {
  keys: string[];
  key: string;
  label: string;
}

export interface EqBand {
  id: string;
  label: string;
  frequency: number;
  gain: number;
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
