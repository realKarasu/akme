import { useRef } from "react";
import type { Theme } from "../types";
import { useStore } from "../store";
import { api, errorText } from "../lib/backend";
import { ACCENTS } from "../lib/defaults";
import { Panel, Row, Segmented, Select, Slider } from "../components/ui";
import { Icon } from "../components/Icon";
import { AKME_COLOURS, SKINS, skinFamily, skinInfo } from "../lib/skins";

const MAX_BYTES = 15 * 1024 * 1024;


export function ThemePage({
  background,
  onBackground,
}: {
  background: string | null;
  onBackground: (d: string | null) => void;
}) {
  const { settings, update, toast } = useStore();
  const t = settings.theme;
  const file = useRef<HTMLInputElement>(null);
  const edit = (patch: Partial<Theme>) =>
    update((s) => ({ ...s, theme: { ...s.theme, ...patch } }));

  const pick = (f: File | undefined) => {
    if (!f) return;
    if (!f.type.startsWith("image/"))
      return toast("Pick a picture or a GIF.", "bad");
    if (f.size > MAX_BYTES)
      return toast("That file is over 15 MB. Pick a smaller one.", "bad");
    const reader = new FileReader();
    reader.onload = async () => {
      const data = String(reader.result);
      try {
        await api.setBackground(data);
        onBackground(data);
        edit({ background: "custom" });
        toast("Background set.", "good");
      } catch (e) {
        toast(errorText(e), "bad");
      }
    };
    reader.readAsDataURL(f);
  };

  const removeCustom = async () => {
    try {
      await api.setBackground(null);
    } catch {
      /* nothing to remove */
    }
    onBackground(null);
    edit({ background: "sky" });
  };

  const skin = skinInfo(t.skin);
  const family = skinFamily(skin);
  const nebula = family === "nebula";
  const akme = family === "akme";
  const ownBackdrop = nebula || akme;
  const swatches = nebula ? ACCENTS : skin.accents;

  return (
    <div className="page">
      <Panel
        title="Style"
        subtitle="The whole look of the app. Your settings and presets stay the same."
      >
        <div className="skin-grid" role="radiogroup" aria-label="Style">
          {SKINS.filter((k) => !k.base).map((k) => {
            const on = family === k.id;
            // Akmē keeps the colour of light already picked.
            const pickSkin = () => {
              if (!on) edit({ skin: k.id, accent: k.accent });
            };
            // The card of the style in use shows its colour of light.
            const shown = on ? skin : k;
            const [bg, surface, text, muted] = shown.sample;
            return (
              <button
                key={k.id}
                type="button"
                role="radio"
                aria-checked={on}
                className={`skin-card ${on ? "active" : ""}`}
                onClick={pickSkin}
              >
                <span
                  className={`skin-sample skin-sample-${k.id}`}
                  style={{ background: bg, color: text }}
                  aria-hidden="true"
                >
                  <span className="ss-side" style={{ background: surface }}>
                    <i style={{ background: shown.accent }} />
                    <i style={{ background: muted }} />
                    <i style={{ background: muted }} />
                  </span>
                  <span className="ss-main">
                    <span className="ss-panel" style={{ background: surface }}>
                      <i className="ss-line" style={{ background: text }} />
                      <i className="ss-track" style={{ background: muted }}>
                        <b style={{ background: shown.accent }} />
                      </i>
                    </span>
                    <span
                      className="ss-panel"
                      style={{ background: surface }}
                    />
                  </span>
                </span>
                <span className="skin-name">{k.name}</span>
                <span className="skin-blurb muted small">{k.blurb}</span>
              </button>
            );
          })}
        </div>
      </Panel>

      {akme && (
        <Panel title="Light" subtitle="The colour of the curves behind the panels, of the logo and of the accent. The rest of the look stays the same.">
          <div className="light-choices" role="radiogroup" aria-label="Colour of the light">
            {AKME_COLOURS.map((k) => (
              <button
                key={k.id}
                type="button"
                role="radio"
                aria-checked={skin.id === k.id}
                className={`light-choice ${skin.id === k.id ? "active" : ""}`}
                onClick={() => edit({ skin: k.id, accent: k.accent })}
              >
                <span className="bg-sample bg-sample-akme" data-glow={k.glow} />
                <span>{k.base ? k.name : "Red light"}</span>
              </button>
            ))}
          </div>
        </Panel>
      )}

      {ownBackdrop && (
        <Panel
          title="Background"
          subtitle={nebula ? "A night sky with live stars, or a picture or GIF of your own." : "Curves of light in the colour picked above, or a picture or GIF of your own."}
        >
          <div className="bg-choices">
            <button
              type="button"
              className={`bg-choice ${t.background !== "custom" ? "active" : ""}`}
              onClick={() => edit({ background: "sky" })}
            >
              <span className={`bg-sample ${nebula ? "bg-sample-sky" : "bg-sample-akme"}`} />
              <span>{nebula ? "Night sky" : "Curves of light"}</span>
            </button>
            <button
              type="button"
              className={`bg-choice ${t.background === "custom" ? "active" : ""}`}
              onClick={() =>
                background
                  ? edit({ background: "custom" })
                  : file.current?.click()
              }
            >
              <span
                className="bg-sample"
                style={
                  background
                    ? { backgroundImage: `url(${background})` }
                    : undefined
                }
              >
                {!background && <Icon name="image" size={28} />}
              </span>
              <span>Your picture</span>
            </button>
          </div>
          <div className="toolbar">
            <button
              type="button"
              className="btn"
              onClick={() => file.current?.click()}
            >
              <Icon name="image" size={15} /> Choose picture or GIF
            </button>
            {background && (
              <button
                type="button"
                className="btn ghost"
                onClick={removeCustom}
              >
                <Icon name="trash" size={15} /> Remove
              </button>
            )}
            <input
              ref={file}
              type="file"
              accept="image/*"
              hidden
              onChange={(e) => pick(e.target.files?.[0])}
            />
          </div>
        </Panel>
      )}

      <Panel
        title="Look"
        subtitle={
          nebula
            ? undefined
            : `Accent for ${skinInfo(family).name}. Font and corners come with the style.`
        }
      >
        <Row title="Accent colour">
          <div className="swatches">
            {swatches.map((a) => (
              <button
                key={a}
                type="button"
                className={`swatch ${t.accent.toLowerCase() === a ? "active" : ""}`}
                style={{ background: a }}
                aria-label={`Accent ${a}`}
                onClick={() => edit({ accent: a })}
              />
            ))}
            <label className="swatch custom" title="Any colour">
              <input
                type="color"
                value={t.accent}
                onChange={(e) => edit({ accent: e.target.value })}
                aria-label="Any accent colour"
              />
            </label>
          </div>
        </Row>
        {nebula && (
          <>
            <div className="row-slider">
              <Slider
                label="Glass"
                value={t.effect}
                min={0}
                max={100}
                step={1}
                def={60}
                unit="%"
                onChange={(v) => edit({ effect: v })}
              />
            </div>
            <Row title="Font">
              <Select
                label="Font"
                value={t.font}
                onChange={(v) => edit({ font: v })}
                options={[
                  { value: "hanken", label: "Hanken Grotesk" },
                  { value: "segoe", label: "Segoe UI" },
                  { value: "bahnschrift", label: "Bahnschrift" },
                  { value: "mono", label: "JetBrains Mono" },
                ]}
              />
            </Row>
            <Row title="Corners">
              <Segmented
                value={t.radius}
                onChange={(v) => edit({ radius: v })}
                options={[
                  { value: "sharp", label: "Sharp" },
                  { value: "soft", label: "Soft" },
                  { value: "round", label: "Round" },
                ]}
              />
            </Row>
          </>
        )}
        <div className="toolbar">
          <button
            type="button"
            className="btn ghost"
            onClick={() =>
              edit({
                skin: "akme",
                accent: "#ff4d5a",
                background: "sky",
                effect: 60,
                font: "hanken",
                radius: "soft",
              })
            }
          >
            <Icon name="reset" size={15} /> Default look
          </button>
        </div>
      </Panel>
    </div>
  );
}
