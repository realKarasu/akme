import { useMemo, useState } from "react";
import type { ColorParams, Tone } from "../types";
import { useStore } from "../store";
import { api, errorText } from "../lib/backend";
import { NEUTRAL_COLOR, NEUTRAL_TONE } from "../lib/math";
import { applyColor, applyGamma, setColor, setTone, toneOf } from "../lib/presets";
import { Chip, Panel, Segmented, Slider, Toggle } from "../components/ui";
import { CurveGraph } from "../components/CurveGraph";
import { Preview, Thumb } from "../components/Preview";
import { Icon } from "../components/Icon";
import { gpuName, vendorLabel, vibranceNote } from "../lib/gpu";
import { osName } from "../lib/platform";

const PIC_KEY = "akme-preview-picture-2";

const calibrationSteps = [
  ["Brightness", "Open the monitor menu and adjust Brightness or Backlight until this white area feels like paper in the same room.", [255]],
  ["Shadows", "Look for a gradual change from black to dark grey. If several patches disappear, check the monitor's black level and disable shadow enhancement.", [0, 4, 8, 12, 16, 24, 32]],
  ["Highlights", "Lower contrast in the monitor menu until the pale patches remain distinct from white.", [224, 232, 240, 244, 248, 252, 255]],
  ["Gamma", "Select the monitor's 2.2 gamma preset if available. Check that the middle shades progress smoothly.", [0, 32, 64, 96, 128, 160, 192, 224, 255]],
  ["Sharpness", "Use native resolution. Adjust Sharpness until the edges between grey bands look clean, without bright outlines.", [64, 160, 64, 160, 64, 160]],
  ["White balance", "Start with the monitor's sRGB or 6500 K preset. Look across the grey patches for a consistent neutral tint.", [64, 96, 128, 160, 192, 224]],
] as const;

function CalibrationGuide({ label, preferredMode }: Pick<import("../types").MonitorInfo, "label" | "preferredMode">) {
  const [step, setStep] = useState(0);
  const [title, instruction, levels] = calibrationSteps[step];
  return (
    <section className="panel">
      <h2>Screen setup guide · {label}</h2>
      <p>Move this window onto {label}. Use your usual room lighting, turn off HDR and night light, and start with neutral tone and colour settings.</p>
      <h3>{step + 1} / {calibrationSteps.length} · {title}</h3>
      <p>{instruction}</p>
      {title === "Sharpness" && preferredMode && <p>{label} reports {preferredMode.join(" × ")} as its preferred resolution. Select it in system display settings.</p>}
      <div role="img" aria-label={title + " test pattern"} style={{ display: "flex", height: 110 }}>
        {levels.map((level, index) => <span key={index} style={{ flex: 1, background: `rgb(${level} ${level} ${level})` }} />)}
      </div>
      <div className="adjust-foot">
        <button className="btn ghost" disabled={step === 0} onClick={() => setStep(step - 1)}>Previous</button>
        <button className="btn" onClick={() => setStep((step + 1) % calibrationSteps.length)}>
          {step === calibrationSteps.length - 1 ? "Start again" : "Next"}
        </button>
      </div>
    </section>
  );
}

export function CalibrationPage() {
  const { settings, monitors, update } = useStore();
  const mon = monitors.find((m) => m.id === settings.selectedMonitor) ?? monitors[0];
  return (
    <div className="page">
      <section className="hero panel">
        <div className="hero-text">
          <h1>Calibration</h1>
          <div className="pills">
            {monitors.map((m) => (
              <button key={m.id} className={`pill ${m === mon ? "active" : ""}`} aria-pressed={m === mon}
                onClick={() => update((s) => ({ ...s, selectedMonitor: m.id }))}>
                {m.label}
              </button>
            ))}
            {!mon && <span>No screen found.</span>}
          </div>
        </div>
      </section>
      {mon && <CalibrationGuide key={mon.id} label={mon.label} preferredMode={mon.preferredMode} />}
    </div>
  );
}

export function DisplayPage() {
  const { settings, monitors, info, update, replace, toast } = useStore();
  const [tab, setTab] = useState<"tone" | "color">("tone");
  const [picture, setPictureState] = useState(() => localStorage.getItem(PIC_KEY) ?? "rob-run");
  const [strip, setStrip] = useState<"gamma" | "color">("gamma");
  const setPicture = (id: string) => {
    setPictureState(id);
    localStorage.setItem(PIC_KEY, id);
  };

  const monId = settings.selectedMonitor || monitors[0]?.id || "";
  const mon = monitors.find((m) => m.id === monId);
  const tone = toneOf(settings, monId);
  const color = settings.color;
  const strength = info.gammaStrength[monId];

  const look = useMemo(() => ({ tone, color }), [tone, color]);

  const editTone = (patch: Partial<Tone>) => update((s) => setTone(s, monId, { ...toneOf(s, monId), ...patch }));
  const editColor = (patch: Partial<ColorParams>) => update((s) => setColor(s, { ...s.color, ...patch }));

  const reset = async () => {
    try {
      replace(await api.resetDisplay(settings));
      toast("Every screen is back to its original look.", "good");
    } catch (e) {
      toast(errorText(e), "bad");
    }
  };

  return (
    <div className="page display-page">
      <section className="hero panel">
        <div className="hero-text">
          <div className="hero-title">
            <h1>Display Tuning</h1>
            <Chip tone={settings.tuningOn ? "good" : "plain"}>{settings.tuningOn ? "ON" : "OFF"}</Chip>
          </div>
          <p className="muted">Shape gamma, contrast and colour for each screen. Changes show up live, in game and on the desktop.</p>
          <div className="pills">
            {monitors.map((m) => (
              <button
                key={m.id}
                type="button"
                className={`pill ${m.id === monId ? "active" : ""}`}
                onClick={() => update((s) => ({ ...s, selectedMonitor: m.id }))}
              >
                <Icon name="display" size={15} />
                {m.label}
                {m.primary && <span className="muted small"> main</span>}
                <span className="muted small">
                  {m.width}x{m.height}
                </span>
                <span className={`vendor-tag vendor-${m.vendor ?? "generic"}`} title={`${gpuName(m)}. Vibrance: ${m.vibrance}`}>
                  {vendorLabel(m.vendor)}
                </span>
                <span className="pill-gpu muted small">{gpuName(m)}</span>
              </button>
            ))}
            {monitors.length === 0 && <span className="muted small">No screen found.</span>}
          </div>
        </div>
        <div className="hero-toggle">
          <span className="muted small">Tuning</span>
          <Toggle big on={settings.tuningOn} label="Tuning on or off" onChange={(v) => update((s) => ({ ...s, tuningOn: v }))} />
        </div>
      </section>

      <div className="display-grid">
        <Panel
          className="adjust"
          title="Adjust"
          subtitle="Double-click a slider to put it back to normal."
          right={
            <Segmented
              value={tab}
              onChange={setTab}
              options={[
                { value: "tone", label: "Tone" },
                { value: "color", label: "Color" },
              ]}
            />
          }
        >
          {tab === "tone" ? (
            <div className="tone-tab">
              <CurveGraph tone={tone} />
              <Slider label="Gamma" value={tone.gamma} min={0.6} max={3} step={0.01} def={1} onChange={(v) => editTone({ gamma: v })} />
              <Slider label="Brightness" value={tone.brightness} min={-20} max={20} step={1} def={0} onChange={(v) => editTone({ brightness: v })} />
              <Slider label="Contrast" value={tone.contrast} min={70} max={130} step={1} def={100} unit="%" onChange={(v) => editTone({ contrast: v })} />
              <div className="rgb">
                <Slider label="Red" accent="#ff6b7d" value={tone.red} min={20} max={180} step={1} def={100} unit="%" onChange={(v) => editTone({ red: v })} />
                <Slider label="Green" accent="#6bff9c" value={tone.green} min={20} max={180} step={1} def={100} unit="%" onChange={(v) => editTone({ green: v })} />
                <Slider label="Blue" accent="#6bb5ff" value={tone.blue} min={20} max={180} step={1} def={100} unit="%" onChange={(v) => editTone({ blue: v })} />
              </div>
              {strength !== undefined && strength < 0.995 && (
                <p className="note warn">
                  Windows limits how far a screen curve can go without admin rights. Akmē applies {Math.round(strength * 100)}% of this curve on{" "}
                  {mon?.label ?? "this screen"}.
                </p>
              )}
            </div>
          ) : (
            <div className="color-tab">
              {!info.magnifier && (
                <p className="note warn">
                  {info.platform === "windows"
                    ? "Windows colour effects are not available on this PC, so hue and saturation can't be applied."
                    : `Hue, saturation and the colour boost use a Windows feature, so they do nothing on ${osName(info.platform)}. Vibrance works only where the graphics driver offers it (NVIDIA on Linux).`}
                </p>
              )}
              <Slider label="Hue" value={color.hue} min={-180} max={180} step={1} def={0} unit="°" onChange={(v) => editColor({ hue: v })} />
              <div className="hue-bar" />
              <Slider label="Saturation" value={color.saturation} min={0} max={350} step={1} def={100} unit="%" onChange={(v) => editColor({ saturation: v })} />
              <Slider label="Vibrance" value={color.vibrance} min={0} max={250} step={1} def={100} unit="%" onChange={(v) => editColor({ vibrance: v })} />
              <p className="muted small">
                {mon ? `${mon.label}: ` : ""}
                {vibranceNote(mon)} Colour applies to every screen.
              </p>
            </div>
          )}
          <div className="adjust-foot">
            <button
              type="button"
              className="btn ghost"
              onClick={() => (tab === "tone" ? update((s) => setTone(s, monId, NEUTRAL_TONE)) : update((s) => setColor(s, NEUTRAL_COLOR)))}
            >
              <Icon name="reset" size={15} /> Reset {tab === "tone" ? "tone" : "color"}
            </button>
            <button type="button" className="btn danger" onClick={reset} title="Neutral tone and colour on every screen, originals back">
              <Icon name="power" size={15} /> Reset all screens
            </button>
          </div>
        </Panel>

        <Panel
          className="preview-panel"
          title="Preview"
          subtitle="Drag the line to compare. The picture uses the same math as your screen."
        >
          <Preview look={look} picture={picture} onPicture={setPicture} />
        </Panel>
      </div>

      <Panel
        title="Presets"
        subtitle={strip === "gamma" ? `Tone presets go on ${mon?.label ?? "the selected screen"}.` : "Colour presets go on every screen."}
        right={
          <Segmented
            small
            value={strip}
            onChange={setStrip}
            options={[
              { value: "gamma", label: "Gamma" },
              { value: "color", label: "Color" },
            ]}
          />
        }
      >
        <div className="strip">
          {strip === "gamma"
            ? settings.gammaPresets.map((p) => (
                <button
                  key={p.id}
                  type="button"
                  className={`strip-card ${settings.activeGamma[monId] === p.id ? "active" : ""}`}
                  onClick={() => update((s) => applyGamma(s, p, monId))}
                >
                  <Thumb look={{ tone: p.tone, color: NEUTRAL_COLOR }} picture="rob-run" width={150} height={84} />
                  <span>{p.name}</span>
                </button>
              ))
            : settings.colorPresets.map((p) => (
                <button
                  key={p.id}
                  type="button"
                  className={`strip-card ${settings.activeColor === p.id ? "active" : ""}`}
                  onClick={() => update((s) => applyColor(s, p))}
                >
                  <Thumb look={{ tone: NEUTRAL_TONE, color: p.color }} picture="rob-run" width={150} height={84} />
                  <span>{p.name}</span>
                </button>
              ))}
        </div>
      </Panel>
    </div>
  );
}
