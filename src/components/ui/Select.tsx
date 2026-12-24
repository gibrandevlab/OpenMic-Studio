import { useId } from "react";
import { ChevronDown } from "lucide-react";
import type { SelectOption } from "../../types";

interface SelectProps {
  id?: string;
  label: string;
  value: string;
  options: SelectOption[];
  onChange: (value: string) => void;
  hideLabel?: boolean;
  size?: "sm" | "md";
  disabled?: boolean;
  className?: string;
  hint?: string;
}

export function Select({
  id,
  label,
  value,
  options,
  onChange,
  hideLabel = false,
  size = "md",
  disabled = false,
  className = "",
  hint,
}: SelectProps) {
  const generatedId = useId();
  const selectId = id ?? generatedId;
  const padding = size === "sm" ? "py-1.5" : "py-2";

  return (
    <div className={`min-w-0 ${className}`}>
      <label
        htmlFor={selectId}
        className={
          hideLabel
            ? "sr-only"
            : "mb-1 block text-xs font-medium text-slate-400"
        }
      >
        {label}
      </label>
      <div className="relative min-w-0">
        <select
          id={selectId}
          value={value}
          disabled={disabled}
          onChange={(event) => onChange(event.currentTarget.value)}
          className={`w-full appearance-none truncate rounded-lg border border-white/10 bg-[#11141a] pl-3 pr-9 text-sm text-slate-100 transition-colors hover:border-white/20 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent disabled:cursor-not-allowed disabled:opacity-50 ${padding}`}
        >
          {options.map((option) => (
            <option
              key={option.value}
              value={option.value}
              className="bg-[#11141a] text-slate-100"
            >
              {option.label}
            </option>
          ))}
        </select>
        <ChevronDown
          size={16}
          aria-hidden="true"
          className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 text-slate-400"
        />
      </div>
      {hint ? <p className="mt-1 text-xs leading-5 text-slate-400">{hint}</p> : null}
    </div>
  );
}
