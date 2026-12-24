import { useEffect, useId, useState } from "react";

interface SliderProps {
  id?: string;
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  unit?: string;
  description?: string;
  disabled?: boolean;
  onChange: (value: number) => void;
}

export function Slider({
  id,
  label,
  value,
  min,
  max,
  step = 1,
  unit,
  description,
  disabled = false,
  onChange,
}: SliderProps) {
  const generatedId = useId();
  const inputId = id ?? generatedId;
  const descriptionId = description ? `${inputId}-description` : undefined;
  const [draft, setDraft] = useState(String(value));

  useEffect(() => {
    setDraft(String(value));
  }, [value]);

  const clamp = (next: number) => Math.min(max, Math.max(min, next));

  const handleNumberChange = (raw: string) => {
    setDraft(raw);
    const parsed = Number(raw);
    if (raw.trim() !== "" && Number.isFinite(parsed)) {
      onChange(clamp(parsed));
    }
  };

  return (
    <div className="py-2">
      <div className="flex items-center justify-between gap-3">
        <label
          htmlFor={inputId}
          className={`min-w-0 text-sm font-medium text-slate-200 ${
            disabled ? "opacity-60" : ""
          }`}
        >
          {label}
        </label>
        <div className="flex shrink-0 items-center gap-1.5">
          <input
            type="number"
            inputMode="decimal"
            aria-label={`${label} (nilai angka)`}
            value={draft}
            min={min}
            max={max}
            step={step}
            disabled={disabled}
            onChange={(event) => handleNumberChange(event.currentTarget.value)}
            onBlur={() => setDraft(String(value))}
            className="w-16 rounded-md border border-white/10 bg-[#11141a] px-2 py-1 text-right text-sm tabular-nums text-slate-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent disabled:cursor-not-allowed disabled:opacity-50"
          />
          {unit ? (
            <span className="w-6 text-xs text-slate-400" aria-hidden="true">
              {unit}
            </span>
          ) : null}
        </div>
      </div>
      <input
        id={inputId}
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        disabled={disabled}
        aria-describedby={descriptionId}
        onChange={(event) => onChange(clamp(Number(event.currentTarget.value)))}
        className="mt-2 h-1.5 w-full cursor-pointer accent-accent disabled:cursor-not-allowed disabled:opacity-50"
      />
      {description ? (
        <p id={descriptionId} className="mt-1 text-xs leading-5 text-slate-400">
          {description}
        </p>
      ) : null}
      <div
        className="mt-1 flex justify-between text-[11px] tabular-nums text-slate-500"
        aria-hidden="true"
      >
        <span>
          {min}
          {unit ? ` ${unit}` : ""}
        </span>
        <span>
          {max}
          {unit ? ` ${unit}` : ""}
        </span>
      </div>
    </div>
  );
}
