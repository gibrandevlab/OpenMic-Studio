import { useMemo, useRef, useState } from "react";
import type { KeyboardEvent, PointerEvent } from "react";
import { EQ_GAIN_RANGE } from "../data/eqPresets";
import {
  EQ_MAX_FREQUENCY,
  EQ_MIN_FREQUENCY,
  frequencyToRatio,
  magnitudeDb,
  ratioToFrequency,
} from "../lib/eq";
import type { EqBandParams } from "../types";

const VIEW_WIDTH = 800;
const VIEW_HEIGHT = 260;
const PLOT = { left: 44, right: 784, top: 14, bottom: 216 };
const PLOT_WIDTH = PLOT.right - PLOT.left;
const PLOT_HEIGHT = PLOT.bottom - PLOT.top;
const PLOT_MID = (PLOT.top + PLOT.bottom) / 2;

const FREQUENCY_TICKS = [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000];
const DB_TICKS = [12, 6, 0, -6, -12];
const CURVE_SAMPLES = 240;

interface EqCurveProps {
  bands: EqBandParams[];
  active: boolean;
  /** Hanya mode Pro yang mengizinkan drag/keyboard pada titik band. */
  editable: boolean;
  disabled?: boolean;
  onChangeBand?: (
    index: number,
    patch: Partial<Pick<EqBandParams, "frequency" | "gainDb">>,
  ) => void;
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

function xForFrequency(frequency: number): number {
  return PLOT.left + frequencyToRatio(frequency) * PLOT_WIDTH;
}

function yForGain(gainDb: number): number {
  return PLOT_MID - (gainDb / 12) * (PLOT_HEIGHT / 2);
}

function formatTick(frequency: number): string {
  if (frequency >= 1000) {
    const khz = frequency / 1000;
    return `${Number.isInteger(khz) ? khz : khz.toFixed(1)}k`;
  }
  return String(frequency);
}

function formatFrequency(frequency: number): string {
  if (frequency >= 1000) {
    const khz = frequency / 1000;
    return `${Number.isInteger(khz) ? khz : khz.toFixed(2)} kHz`;
  }
  return `${frequency.toFixed(frequency >= 100 ? 0 : 1)} Hz`;
}

function roundGain(value: number): number {
  const step = EQ_GAIN_RANGE.step;
  const rounded = Math.round(value / step) * step;
  return clamp(rounded, EQ_GAIN_RANGE.min, EQ_GAIN_RANGE.max);
}

function roundFrequency(value: number): number {
  const rounded = value >= 1000 ? Math.round(value / 10) * 10 : Math.round(value);
  return clamp(rounded, EQ_MIN_FREQUENCY, EQ_MAX_FREQUENCY);
}

export function EqCurve({
  bands,
  active,
  editable,
  disabled = false,
  onChangeBand,
}: EqCurveProps) {
  const svgRef = useRef<SVGSVGElement | null>(null);
  const [dragIndex, setDragIndex] = useState<number | null>(null);
  const interactive = editable && !disabled;

  const path = useMemo(() => {
    const points: string[] = [];
    for (let step = 0; step <= CURVE_SAMPLES; step += 1) {
      const ratio = step / CURVE_SAMPLES;
      const frequency = ratioToFrequency(ratio);
      const gain = clamp(magnitudeDb(bands, frequency, 48000, active), -20, 20);
      const x = PLOT.left + ratio * PLOT_WIDTH;
      const y = yForGain(gain);
      points.push(
        `${step === 0 ? "M" : "L"}${x.toFixed(2)} ${y.toFixed(2)}`,
      );
    }
    return points.join(" ");
  }, [bands, active]);

  const valuesFromPointer = (event: PointerEvent<SVGSVGElement>) => {
    const svg = svgRef.current;
    if (!svg) {
      return null;
    }
    const rect = svg.getBoundingClientRect();
    if (rect.width === 0 || rect.height === 0) {
      return null;
    }
    const x = ((event.clientX - rect.left) / rect.width) * VIEW_WIDTH;
    const y = ((event.clientY - rect.top) / rect.height) * VIEW_HEIGHT;
    const ratio = clamp((x - PLOT.left) / PLOT_WIDTH, 0, 1);
    const frequency = roundFrequency(ratioToFrequency(ratio));
    const gainDb = roundGain((PLOT_MID - y) / (PLOT_HEIGHT / 24));
    return { frequency, gainDb };
  };

  const handlePointerDown = (
    index: number,
    event: PointerEvent<SVGCircleElement>,
  ) => {
    if (!interactive) {
      return;
    }
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    setDragIndex(index);
  };

  const handlePointerMove = (event: PointerEvent<SVGSVGElement>) => {
    if (dragIndex === null || !interactive) {
      return;
    }
    const values = valuesFromPointer(event);
    if (values) {
      onChangeBand?.(dragIndex, values);
    }
  };

  const handlePointerEnd = () => {
    setDragIndex(null);
  };

  const handleKeyDown = (
    index: number,
    event: KeyboardEvent<SVGCircleElement>,
  ) => {
    if (!interactive) {
      return;
    }
    const band = bands[index];
    if (!band) {
      return;
    }
    if (event.key === "ArrowUp" || event.key === "ArrowDown") {
      event.preventDefault();
      const delta = event.key === "ArrowUp" ? 0.5 : -0.5;
      onChangeBand?.(index, { gainDb: roundGain(band.gainDb + delta) });
    } else if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
      event.preventDefault();
      const factor = event.key === "ArrowRight" ? 1.1 : 1 / 1.1;
      onChangeBand?.(index, {
        frequency: roundFrequency(band.frequency * factor),
      });
    }
  };

  return (
    <svg
      ref={svgRef}
      viewBox={`0 0 ${VIEW_WIDTH} ${VIEW_HEIGHT}`}
      role="img"
      aria-label="Kurva respons frekuensi equalizer"
      className={`w-full touch-none select-none ${
        interactive ? "cursor-default" : ""
      }`}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerEnd}
      onPointerCancel={handlePointerEnd}
      onLostPointerCapture={handlePointerEnd}
    >
      <rect
        x={PLOT.left}
        y={PLOT.top}
        width={PLOT_WIDTH}
        height={PLOT_HEIGHT}
        rx={8}
        fill="#11141a"
        stroke="rgba(255,255,255,0.08)"
      />

      {DB_TICKS.map((db) => {
        const y = yForGain(db);
        return (
          <g key={`db-${db}`}>
            <line
              x1={PLOT.left}
              x2={PLOT.right}
              y1={y}
              y2={y}
              stroke={db === 0 ? "rgba(255,255,255,0.22)" : "rgba(255,255,255,0.06)"}
              strokeWidth={1}
            />
            <text
              x={PLOT.left - 8}
              y={y + 3}
              textAnchor="end"
              fontSize={10}
              fill="#94a3b8"
            >
              {db > 0 ? `+${db}` : db}
            </text>
          </g>
        );
      })}

      {FREQUENCY_TICKS.map((frequency) => {
        const x = xForFrequency(frequency);
        return (
          <g key={`freq-${frequency}`}>
            <line
              x1={x}
              x2={x}
              y1={PLOT.top}
              y2={PLOT.bottom}
              stroke="rgba(255,255,255,0.06)"
              strokeWidth={1}
            />
            <text
              x={x}
              y={PLOT.bottom + 16}
              textAnchor="middle"
              fontSize={10}
              fill="#94a3b8"
            >
              {formatTick(frequency)}
            </text>
          </g>
        );
      })}

      <text x={8} y={PLOT.top + 2} fontSize={10} fill="#64748b">
        dB
      </text>
      <text x={PLOT.right} y={PLOT.bottom + 30} textAnchor="end" fontSize={10} fill="#64748b">
        Hz
      </text>

      <path
        d={path}
        fill="none"
        stroke="#4f8cff"
        strokeWidth={2}
        strokeLinejoin="round"
        opacity={active ? 1 : 0.4}
      />

      {bands.map((band, index) => {
        const x = xForFrequency(band.frequency);
        const y = yForGain(band.gainDb);
        const isDragging = dragIndex === index;
        return (
          <g key={index}>
            <circle
              cx={x}
              cy={y}
              r={isDragging ? 9 : 7}
              fill="#4f8cff"
              stroke="#0f1115"
              strokeWidth={2}
              tabIndex={interactive ? 0 : -1}
              role={interactive ? "slider" : undefined}
              aria-label={
                interactive
                  ? `Band ${index + 1}: ${formatFrequency(band.frequency)}, ${band.gainDb} dB`
                  : undefined
              }
              aria-valuetext={
                interactive
                  ? `${formatFrequency(band.frequency)}, ${band.gainDb} dB`
                  : undefined
              }
              className={
                interactive
                  ? "cursor-grab outline-none focus-visible:stroke-white active:cursor-grabbing"
                  : ""
              }
              onPointerDown={(event) => handlePointerDown(index, event)}
              onKeyDown={(event) => handleKeyDown(index, event)}
            />
            <text
              x={x}
              y={y + 3}
              textAnchor="middle"
              fontSize={9}
              fill="#0f1115"
              pointerEvents="none"
              aria-hidden="true"
            >
              {index + 1}
            </text>
          </g>
        );
      })}
    </svg>
  );
}
