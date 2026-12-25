import { useRef, type KeyboardEvent } from "react";
import { NAV_ITEMS } from "../data/mock";
import type { TabId } from "../types";

interface SidebarProps {
  activeTab: TabId;
  onTabChange: (tab: TabId) => void;
}

export function Sidebar({ activeTab, onTabChange }: SidebarProps) {
  const itemRefs = useRef<Array<HTMLButtonElement | null>>([]);

  const handleKeyDown = (
    event: KeyboardEvent<HTMLButtonElement>,
    index: number,
  ) => {
    let nextIndex: number | null = null;

    if (event.key === "ArrowRight") {
      nextIndex = (index + 1) % NAV_ITEMS.length;
    } else if (event.key === "ArrowLeft") {
      nextIndex = (index - 1 + NAV_ITEMS.length) % NAV_ITEMS.length;
    } else if (event.key === "Home") {
      nextIndex = 0;
    } else if (event.key === "End") {
      nextIndex = NAV_ITEMS.length - 1;
    }

    if (nextIndex === null) {
      return;
    }

    event.preventDefault();
    const nextItem = NAV_ITEMS[nextIndex];
    itemRefs.current[nextIndex]?.focus();
    onTabChange(nextItem.id);
  };

  return (
    <nav
      aria-label="Navigasi utama"
      className="flex shrink-0 items-center gap-1 overflow-x-auto border-b border-white/10 px-5 pt-3"
    >
      {NAV_ITEMS.map((item, index) => {
        const active = item.id === activeTab;

        return (
          <button
            key={item.id}
            ref={(element) => {
              itemRefs.current[index] = element;
            }}
            type="button"
            aria-current={active ? "page" : undefined}
            onClick={() => onTabChange(item.id)}
            onKeyDown={(event) => handleKeyDown(event, index)}
            className={`relative shrink-0 px-3 pb-3 pt-1 text-sm font-semibold transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent ${
              active ? "text-slate-100" : "text-slate-400 hover:text-slate-200"
            }`}
          >
            {item.label}
            {active ? (
              <span
                aria-hidden="true"
                className="absolute inset-x-3 bottom-0 h-[3px] rounded-full bg-accent shadow-[0_0_10px_rgba(79,140,255,0.6)]"
              />
            ) : null}
          </button>
        );
      })}
    </nav>
  );
}
