import { useEffect, useRef, useState } from "react";
import { useStore } from "../store";
import type { Page } from "../types";
import { entries, FOOTER, GROUPS, pageShown, parentMenu, type Entry, type Menu } from "../lib/nav";
import { Icon } from "./Icon";

const KEY = "akme-sidebar-v1";
type Preferences = { compact: boolean; open: string[]; favorites: Page[] };

function initialPreferences(): Preferences {
  const defaults = { compact: window.innerWidth <= 760, open: ["display"], favorites: [] };
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "null");
    if (!saved) return defaults;
    return {
      compact: saved.compact === true,
      open: Array.isArray(saved.open) ? saved.open : defaults.open,
      favorites: Array.isArray(saved.favorites) ? saved.favorites : [],
    };
  } catch {
    return defaults;
  }
}

function toggle<T>(values: T[], value: T) {
  return values.includes(value) ? values.filter((v) => v !== value) : [...values, value];
}

export function Sidebar({ page, onPage }: { page: Page; onPage: (page: Page) => void }) {
  const { info } = useStore();
  const [prefs, setPrefs] = useState(initialPreferences);
  const { compact, open, favorites } = prefs;
  const nav = useRef<HTMLElement>(null);
  const previousPage = useRef(page);
  const activeMenu = parentMenu(page);
  const visible = (item: Entry) => pageShown(item.page, info);
  const pinned = favorites.flatMap((id) => entries.filter((item) => item.page === id && visible(item)));

  useEffect(() => {
    try {
      localStorage.setItem(KEY, JSON.stringify(prefs));
    } catch {
      // Navigation still works when storage is disabled.
    }
  }, [prefs]);

  // A scan or an administrator restart can also change the page.
  useEffect(() => {
    if (previousPage.current === page) return;
    previousPage.current = page;
    if (activeMenu) {
      setPrefs((prev) => prev.open.includes(activeMenu.id) ? prev : { ...prev, open: [...prev.open, activeMenu.id] });
    }
  }, [page, activeMenu]);

  useEffect(() => {
    const frame = requestAnimationFrame(() => {
      nav.current?.querySelector('[aria-current="page"], .nav-parent.active')?.scrollIntoView({ block: "nearest" });
    });
    return () => cancelAnimationFrame(frame);
  }, [page]);

  function link(item: Entry, child = false) {
    const { page: id, label, icon } = item;
    const favorite = favorites.includes(id);
    const action = favorite ? "Remove from favorites" : "Add to favorites";
    return (
      <div key={id} className={`nav-row${child ? " nav-child" : ""}`}>
        <button className={`nav-item${page === id ? " active" : ""}`} title={label} aria-label={label}
          aria-current={page === id ? "page" : undefined} onClick={() => onPage(id)}>
          {!child && <Icon name={icon} />}
          {!compact && <span>{label}</span>}
        </button>
        {!compact && (
          <button className="nav-star" title={action} aria-label={`${action} ? ${label}`} aria-pressed={favorite}
            onClick={() => setPrefs({ ...prefs, favorites: toggle(favorites, id) })}>
            <Icon name="star" size={15} />
          </button>
        )}
      </div>
    );
  }

  function section(item: Entry | Menu) {
    if ("page" in item) return visible(item) ? link(item) : null;
    const children = item.items.filter(visible);
    if (!children.length) return null;
    if (children.length === 1) return link(children[0]);
    const expanded = !compact && open.includes(item.id);
    return (
      <div key={item.id}>
        <button className={`nav-item nav-parent${activeMenu === item && !expanded ? " active" : ""}`}
          aria-label={item.label} title={item.label} aria-expanded={expanded}
          onClick={() => setPrefs({ ...prefs, compact: false,
            open: compact && open.includes(item.id) ? open : toggle(open, item.id) })}>
          <Icon name={item.icon} />
          {!compact && <><span>{item.label}</span><Icon name="chevron" className="nav-chevron" size={14} /></>}
        </button>
        {expanded && <div className="nav-children">{children.map((child) => link(child, true))}</div>}
      </div>
    );
  }

  const sizeLabel = compact ? "Expand sidebar" : "Collapse sidebar";
  return (
    <aside className={`sidebar${compact ? " compact" : ""}`}>
      <nav className="nav-groups" ref={nav} aria-label="Tools">
        {pinned.length > 0 && (
          <div className="nav-group" role="group" aria-label="Favorites">
            {!compact && <div className="nav-title">Favorites</div>}
            {pinned.map((item) => link(item))}
          </div>
        )}
        {GROUPS.map((group) => {
          const rows = group.items.map(section);
          return rows.some(Boolean) && (
            <div className="nav-group" role="group" key={group.label} aria-label={group.label}>
              {!compact && <div className="nav-title">{group.label}</div>}
              {rows}
            </div>
          );
        })}
      </nav>
      <nav className="nav-group nav-footer" aria-label="Settings">
        {FOOTER.map((item) => link(item))}
        <button className="nav-item nav-size" title={sizeLabel} aria-label={sizeLabel}
          onClick={() => setPrefs({ ...prefs, compact: !compact })}>
          <Icon name="sidebar" />
          {!compact && <span>{sizeLabel}</span>}
        </button>
      </nav>
    </aside>
  );
}
