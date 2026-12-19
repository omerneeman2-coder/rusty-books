import { createContext, useCallback, useContext, useState, type MouseEvent, type ReactNode } from "react";
import { api } from "../api";
import { useStore } from "../store";
import type { Book } from "../types";
import { ContextMenu, type MenuItem, type MenuState } from "./ContextMenu";
import { Icon } from "./Icon";

interface MenuCtx {
  openMenu: (m: MenuState) => void;
}
const Ctx = createContext<MenuCtx | null>(null);

export function MenuProvider({ children }: { children: ReactNode }) {
  const [menu, setMenu] = useState<MenuState | null>(null);
  const close = useCallback(() => setMenu(null), []);
  return (
    <Ctx.Provider value={{ openMenu: setMenu }}>
      {children}
      {menu && <ContextMenu menu={menu} onClose={close} />}
    </Ctx.Provider>
  );
}

export function useMenu() {
  const c = useContext(Ctx);
  if (!c) throw new Error("menu missing");
  return c.openMenu;
}

/**
 * Selection + click/context-menu behaviour shared by every book list.
 * Click opens the reader; Ctrl/Shift-click selects; right-click shows actions.
 */
export function useBookActions(visible: Book[], extra?: (targets: number[]) => MenuItem[]) {
  const s = useStore();
  const openMenu = useMenu();
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [anchor, setAnchor] = useState<number | null>(null);

  const onActivate = useCallback(
    (e: MouseEvent, b: Book) => {
      if (e.ctrlKey || e.metaKey) {
        setSelected((prev) => {
          const n = new Set(prev);
          if (n.has(b.id)) n.delete(b.id);
          else n.add(b.id);
          return n;
        });
        setAnchor(b.id);
        return;
      }
      if (e.shiftKey && anchor != null) {
        const ids = visible.map((x) => x.id);
        const a = ids.indexOf(anchor);
        const z = ids.indexOf(b.id);
        if (a >= 0 && z >= 0) {
          const [lo, hi] = a < z ? [a, z] : [z, a];
          setSelected(new Set(ids.slice(lo, hi + 1)));
          return;
        }
      }
      if (selected.size > 0) {
        setSelected(new Set());
        return;
      }
      s.openReader(b.id);
    },
    [anchor, visible, selected.size, s],
  );

  const onMenu = useCallback(
    (e: MouseEvent, b: Book) => {
      e.preventDefault();
      const targets = selected.has(b.id) ? [...selected] : [b.id];
      const multi = targets.length > 1;
      const allFav = targets.every((id) => s.booksById.get(id)?.favorite);
      const items: MenuItem[] = [
        { heading: multi ? `${targets.length} books selected` : b.title },
        ...(!multi ? [{ label: "Open", icon: <Icon name="bookOpen" size={15} />, onClick: () => s.openReader(b.id) }] : []),
        { separator: true },
        { label: "Add to Series…", icon: <Icon name="layers" size={15} />, onClick: () => s.setDialog({ type: "addTo", kind: "series", bookIds: targets }) },
        { label: "Add to Collection…", icon: <Icon name="folder" size={15} />, onClick: () => s.setDialog({ type: "addTo", kind: "collection", bookIds: targets }) },
        ...(!multi ? [{ label: "Edit Metadata…", icon: <Icon name="edit" size={15} />, onClick: () => s.setDialog({ type: "metadata", bookId: b.id }) }] : []),
        { separator: true },
        b.status === "finished" && !multi
          ? { label: "Mark as Unread", icon: <Icon name="undo" size={15} />, onClick: () => s.run(() => api.setStatus(targets, "unread")) }
          : { label: "Mark as Finished", icon: <Icon name="checkCircle" size={15} />, onClick: () => s.run(() => api.setStatus(targets, "finished")) },
        ...(b.status !== "reading" && !multi
          ? [{ label: "Mark as Reading", icon: <Icon name="bookOpen" size={15} />, onClick: () => s.run(() => api.setStatus(targets, "reading")) }]
          : []),
        {
          label: allFav ? "Remove from Favorites" : "Add to Favorites",
          icon: <Icon name="star" size={15} />,
          onClick: () => s.run(() => api.setFavorite(targets, !allFav)),
        },
        ...(!multi ? [{ label: navigator.userAgent.includes("Windows") ? "Show in Explorer" : "Show in folder", icon: <Icon name="external" size={15} />, onClick: () => s.run(() => api.revealBook(b.id)) }] : []),
        ...(extra ? extra(targets) : []),
        { separator: true },
        { label: "Remove from Library…", danger: true, icon: <Icon name="trash" size={15} />, onClick: () => s.setDialog({ type: "remove", bookIds: targets }) },
      ];
      openMenu({ x: e.clientX, y: e.clientY, items });
    },
    [selected, s, openMenu, extra],
  );

  return { selected, setSelected, onActivate, onMenu };
}
