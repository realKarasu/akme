import { useEffect, useState } from "react";
import type { Photo, PhotoAsk, PhotoKind } from "../types";
import { useStore } from "../store";
import { api } from "../lib/backend";
import { Icon } from "./Icon";

// One lookup per part for the whole session. Only found photos stay here: a part with no photo
// is asked again on the next visit, which the backend answers from its own cache.
const cache = new Map<string, Promise<Photo>>();

const askId = (a: PhotoAsk) => `${a.kind}|${a.maker ?? ""}|${a.model}`;

/** Forgets the photos read this session, after the saved ones were deleted. */
export function clearPhotoCache() {
  cache.clear();
}

function lookup(ask: PhotoAsk): Promise<Photo> {
  const id = askId(ask);
  let p = cache.get(id);
  if (!p) {
    p = api.hardwarePhoto(ask);
    cache.set(id, p);
    p.then(
      (r) => !r.dataUrl && cache.delete(id),
      () => cache.delete(id),
    );
  }
  return p;
}

/** The photo of a part: undefined while it loads, null when there is none. */
function usePhoto(ask: PhotoAsk | null, enabled: boolean): Photo | null | undefined {
  const [photo, setPhoto] = useState<Photo | null | undefined>(undefined);
  const id = ask ? askId(ask) : "";
  useEffect(() => {
    if (!ask || !enabled) {
      setPhoto(null);
      return;
    }
    let gone = false;
    setPhoto(undefined);
    lookup(ask)
      .then((p) => !gone && setPhoto(p))
      .catch(() => !gone && setPhoto(null));
    return () => {
      gone = true;
    };
    // The ask is rebuilt on every render; its id says when it changed.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id, enabled]);
  return photo;
}

const OUTLINE: Record<PhotoKind, string> = { board: "part-board", cpu: "part-cpu", gpu: "part-gpu", ram: "part-ram" };

/** A part's product photo, or a plain outline of that kind of part. */
export function ProductPhoto({ ask, kind, label, size = "small" }: { ask: PhotoAsk | null; kind: PhotoKind; label: string; size?: "small" | "large" }) {
  const { settings, update, toast } = useStore();
  const prefs = settings.photos;
  const photo = usePhoto(ask, prefs.show);
  const hidden = !!photo && prefs.hidden.includes(photo.key);
  const url = !hidden && photo?.dataUrl;

  const hide = () => {
    if (!photo) return;
    update((s) => ({ ...s, photos: { ...s.photos, hidden: [...s.photos.hidden.filter((k) => k !== photo.key), photo.key] } }));
    toast("Photo hidden. Settings can show it again.", "good");
  };

  return (
    <figure className={`hw-photo ${size}`}>
      <div className={`hw-photo-frame ${url ? "has-photo" : ""} ${photo === undefined ? "loading" : ""}`}>
        {url ? (
          <img src={url} alt={`${label}, product photo`} title={photo?.source ? `Photo from ${photo.source}` : undefined} draggable={false} />
        ) : (
          <Icon name={OUTLINE[kind]} size={size === "large" ? 72 : 40} className="hw-photo-outline" />
        )}
      </div>
      {url && (
        <figcaption>
          <button type="button" className="btn ghost small hw-photo-hide" onClick={hide}>
            Wrong photo? Hide it
          </button>
        </figcaption>
      )}
    </figure>
  );
}
