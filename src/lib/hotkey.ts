import type { Hotkey } from "../types";

const MODIFIER_CODES = new Set([
  "ControlLeft",
  "ControlRight",
  "ShiftLeft",
  "ShiftRight",
  "AltLeft",
  "AltRight",
  "MetaLeft",
  "MetaRight",
]);

/** Pisahkan label seperti `Ctrl+Shift+M` menjadi bagian-bagian untuk ditampilkan. */
export function hotkeyFromLabel(label: string): Hotkey {
  const keys = label
    .split("+")
    .map((part) => part.trim())
    .filter(Boolean);
  return {
    keys,
    key: (keys[keys.length - 1] ?? "").toLowerCase(),
    label,
  };
}

/**
 * Susun pintasan dari event keyboard (mis. `Ctrl+Shift+KeyM`).
 * Mengembalikan null untuk tombol pengubah saja atau tanpa pengubah.
 */
export function shortcutFromKeyboardEvent(event: KeyboardEvent): string | null {
  if (MODIFIER_CODES.has(event.code)) {
    return null;
  }
  const parts: string[] = [];
  if (event.ctrlKey) {
    parts.push("Ctrl");
  }
  if (event.shiftKey) {
    parts.push("Shift");
  }
  if (event.altKey) {
    parts.push("Alt");
  }
  if (event.metaKey) {
    parts.push("Super");
  }
  if (parts.length === 0) {
    return null;
  }
  if (!event.code) {
    return null;
  }
  parts.push(event.code);
  return parts.join("+");
}

/** Cocokkan event keyboard dengan label pintasan (fallback saat global gagal). */
export function matchesHotkeyLabel(
  event: KeyboardEvent,
  label: string,
): boolean {
  const parts = label
    .split("+")
    .map((part) => part.trim())
    .filter(Boolean);
  if (parts.length === 0) {
    return false;
  }
  const keyPart = parts[parts.length - 1].toLowerCase();
  const lowered = parts.map((part) => part.toLowerCase());
  const hasCtrl = lowered.includes("ctrl") || lowered.includes("control");
  const hasShift = lowered.includes("shift");
  const hasAlt = lowered.includes("alt");
  const hasMeta = lowered.some((part) =>
    ["cmd", "command", "super", "meta"].includes(part),
  );
  if (
    event.ctrlKey !== hasCtrl ||
    event.shiftKey !== hasShift ||
    event.altKey !== hasAlt ||
    event.metaKey !== hasMeta
  ) {
    return false;
  }
  const eventKey = event.key.toLowerCase();
  let key = keyPart;
  if (key.startsWith("key")) {
    key = key.slice(3);
  } else if (key.startsWith("digit")) {
    key = key.slice(5);
  }
  if (key === "space") {
    return event.code === "Space" || event.key === " ";
  }
  return eventKey === key || event.code.toLowerCase() === keyPart;
}
