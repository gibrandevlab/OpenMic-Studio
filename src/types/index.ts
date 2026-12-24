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

export interface MicDevice {
  id: string;
  name: string;
  detail: string;
  sampleRate: number;
  channels: number;
  available: boolean;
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
