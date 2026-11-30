import type { CSSProperties } from "react";
import type { FpsReading, FpsSettings } from "../types";
import "./fps.css";

const show = (v: number, digits = 0) => (v > 0 ? v.toFixed(digits) : "--");
const part = (v: number | null | undefined, unit: string, digits = 0) => (v == null ? `--${unit}` : `${v.toFixed(digits)}${unit}`);

const GRAPH_W = 182;
const GRAPH_H = 30;

/** Width of the counter in units. One unit is one pixel on a 1080p screen at size 100. */
export const FPS_WIDTH = 200;

/** Height of the counter in units. Mirrors fps_rect in engine.rs. */
export function fpsHeight(look: FpsSettings): number {
  if (!look.showFps) return 52;
  return 76 + (look.graph ? 42 : 0) + (look.details ? 42 : 0);
}

/** A made up reading for previews. */
export const FPS_DEMO: FpsReading = {
  state: "running",
  fps: 143.6,
  ms: 6.96,
  low: 97.2,
  exe: "game.exe",
  gaps: Array.from({ length: 90 }, (_, i) => 6.9 + Math.sin(i / 5) * 0.7 + (i % 31 === 17 ? 5.5 : 0) + (i % 7) * 0.12),
  sys: { cpu: 38, gpu: 97, gpuTemp: 64, vram: 9.4, ram: 18.2 },
};

/** Frame times as a line, newest on the right. A steady game draws a flat line in the middle. */
function Graph({ gaps }: { gaps: number[] }) {
  const sorted = [...gaps].sort((a, b) => a - b);
  const median = sorted[Math.floor(sorted.length / 2)] ?? 0;
  const top = Math.max(median * 2, sorted[sorted.length - 1] ?? 0, 1);
  const step = GRAPH_W / Math.max(gaps.length - 1, 1);
  const points = gaps.map((g, i) => `${(i * step).toFixed(1)},${(GRAPH_H - 1 - (g / top) * (GRAPH_H - 2)).toFixed(1)}`).join(" ");
  return (
    <svg className="fps-graph" viewBox={`0 0 ${GRAPH_W} ${GRAPH_H}`} preserveAspectRatio="none" aria-hidden="true">
      <line className="fps-graph-base" x1="0" x2={GRAPH_W} y1={GRAPH_H - 0.5} y2={GRAPH_H - 0.5} />
      {gaps.length > 1 && <polyline className="fps-graph-line" points={points} />}
    </svg>
  );
}

/** The counter itself. Sizes follow the --u custom property of a parent (one unit). */
export function FpsView({ reading, look }: { reading: FpsReading | null; look: FpsSettings }) {
  const running = !reading || reading.state === "running";
  const onlySys = !look.showFps;
  const sys = look.details || onlySys ? (reading?.sys ?? null) : null;
  const ink = /^#[0-9a-f]{6}$/i.test(look.color) ? look.color : "#f2f4f7";
  const plate = Math.min(100, Math.max(0, look.background)) / 100;
  const style = { "--ink": ink, "--plate": plate } as CSSProperties;

  return (
    <div className={`fps ${onlySys ? "only-sys" : ""}`} style={style}>
      {!onlySys &&
        (running ? (
          <>
            <div className="fps-main">
              <span className="fps-value">{show(reading?.fps ?? 0)}</span>
              <span className="fps-unit">FPS</span>
            </div>
            <div className="fps-meta">
              <span>{show(reading?.ms ?? 0, 1)} ms</span>
              <span>1% {show(reading?.low ?? 0)}</span>
            </div>
          </>
        ) : (
          <div className="fps-note">{reading.state === "needsAdmin" ? "FPS needs Luna as administrator" : "FPS counter unavailable"}</div>
        ))}
      {!onlySys && look.graph && <Graph gaps={running ? (reading?.gaps ?? []) : []} />}
      {(sys || onlySys) && (
        <div className="fps-sys">
          <div className="fps-sys-row">
            <span>CPU {part(sys?.cpu, "%")}</span>
            <span>GPU {part(sys?.gpu, "%")}</span>
            {sys?.gpuTemp != null && <span>{sys.gpuTemp.toFixed(0)}°C</span>}
          </div>
          <div className="fps-sys-row">
            <span>VRAM {part(sys?.vram, " GB", 1)}</span>
            <span>RAM {part(sys?.ram, " GB", 1)}</span>
          </div>
        </div>
      )}
    </div>
  );
}
