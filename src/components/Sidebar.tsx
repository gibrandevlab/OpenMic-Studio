import { useRef, type KeyboardEvent } from "react";
import {
  AudioLines,
  CircleDot,
  Library,
  Settings,
  SlidersHorizontal,
  Sparkles,
  type LucideIcon,
} from "lucide-react";
import { APP_VERSION, NAV_ITEMS } from "../data/mock";
import type { TabId } from "../types";

const TAB_ICONS: Record<TabId, LucideIcon> = {
  control: SlidersHorizontal,
  equalizer: AudioLines,
  effects: Sparkles,
  recorder: CircleDot,
  library: Library,
  settings: Settings,
};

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

    if (event.key === "ArrowDown") {
      nextIndex = (index + 1) % NAV_ITEMS.length;
    } else if (event.key === "ArrowUp") {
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
    <aside className="flex w-56 shrink-0 flex-col border-r border-white/10 bg-card/60">
      <nav
        aria-label="Navigasi utama"
        className="flex flex-1 flex-col gap-1 overflow-y-auto overflow-x-hidden p-3"
      >
        {NAV_ITEMS.map((item, index) => {
          const Icon = TAB_ICONS[item.id];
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
              className={`flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-left text-sm font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent ${
                active
                  ? "bg-accent/15 text-accent"
                  : "text-slate-300 hover:bg-white/5 hover:text-slate-100"
              }`}
            >
              <Icon size={18} aria-hidden="true" className="shrink-0" />
              <span className="truncate">{item.label}</span>
            </button>
          );
        })}
      </nav>
      <p className="border-t border-white/10 px-4 py-3 text-[11px] text-slate-500">
        UI mock · v{APP_VERSION}
      </p>
    </aside>
  );
}
