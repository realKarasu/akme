import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import type { FpsFrame } from "../types";
import { isTauri } from "../lib/backend";
import { defaultSettings } from "../lib/defaults";
import { FPS_DEMO, FpsView } from "../components/FpsView";
import "./overlay.css";

// Opened in a browser, the window shows a made up reading with everything on.
const DEMO: FpsFrame = { ...FPS_DEMO, look: { ...defaultSettings().fps, enabled: true, graph: true, details: true } };

function FpsOverlay() {
  const [frame, setFrame] = useState<FpsFrame | null>(isTauri ? null : DEMO);
  useEffect(() => {
    if (!isTauri) return;
    let off: (() => void) | undefined;
    let gone = false;
    import("@tauri-apps/api/event").then(({ listen }) =>
      listen<FpsFrame>("fps", (e) => setFrame(e.payload)).then((u) => {
        if (gone) u();
        else off = u;
      }),
    );
    return () => {
      gone = true;
      off?.();
    };
  }, []);

  // Nothing is drawn before the first reading: Luna sends the look with it.
  if (!frame) return null;
  const { look, ...reading } = frame;
  return (
    <div className="fps-window">
      <FpsView reading={reading} look={look} />
    </div>
  );
}

createRoot(document.getElementById("root")!).render(<FpsOverlay />);
