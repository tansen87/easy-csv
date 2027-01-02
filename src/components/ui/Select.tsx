import {
  useState,
  useRef,
  useEffect,
  useLayoutEffect,
  useCallback,
} from "react";
import { createPortal } from "react-dom";
import { ChevronDown } from "lucide-react";
import * as ScrollAreaPrimitive from "@radix-ui/react-scroll-area";
import { cn } from "@/lib/utils";
import { ScrollBar } from "@/components/ui/ScrollArea";

interface SelectProps {
  value: string;
  onChange: (value: string) => void;
  options: { label: string; value: string }[];
  placeholder?: string;
  size?: "sm" | "md";
  /** Container width. Defaults to full width of the parent. */
  width?: string | number;
  /**
   * Overrides the input's height (the default is `h-8`). `cn` is tail-merge, so
   * a later `h-7` wins — useful when a dense row needs
   * a shorter control to match its neighbours.
   */
  height?: string;
  /**
   * The open dropdown's max height, as a class (default `max-h-36`). Pass e.g.
   * `max-h-48` to show more options before the list starts scrolling.
   */
  listMaxHeight?: string;
  /**
   * Accessible name forwarded to the internal `input[role=combobox]`. The
   * rendered markup has no label element, so without this the combobox has no
   * programmatically-associated name (a11y + `getByRole(name)` in tests).
   */
  ariaLabel?: string;
  /**
   * Open the list above the field when there is not enough room below. Off by
   * default: most call sites sit in dialogs with room underneath, and flipping
   * there would look like a glitch. Needed inside short scroll containers
   * (design 044's version log), where a list near the bottom edge would
   * otherwise be clipped by the container instead of the viewport.
   */
  flip?: boolean;
  /**
   * Extra classes for the open list. `portal` mode needs this when the host
   * surface stacks higher than the list's default `z-[60]` - inside the
   * settings dialog (`z-100`) the list would otherwise render behind it.
   */
  listClassName?: string;
  /**
   * Render the open list in a body portal with fixed positioning. Needed
   * inside the right-click quick panels: their scroll body clips an in-flow
   * dropdown, so a list near the bottom would cut off and scroll the body
   * instead. The list follows its input on resize and scroll (design 055).
   */
  portal?: boolean;
}

export function Select({
  value,
  onChange,
  options,
  placeholder = "Search or select...",
  size = "sm",
  width,
  height,
  listMaxHeight = "max-h-40",
  listClassName,
  ariaLabel,
  flip = false,
  portal = false,
}: SelectProps) {
  const [isOpen, setIsOpen] = useState(false);
  const [openUp, setOpenUp] = useState(false);
  const [anchorRect, setAnchorRect] = useState<{
    left: number;
    top: number;
    width: number;
    bottom: number;
  } | null>(null);
  const [searchValue, setSearchValue] = useState("");
  const [activeIndex, setActiveIndex] = useState(-1);
  const dropdownRef = useRef<HTMLDivElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const portalListRef = useRef<HTMLDivElement>(null);
  // Focus fires between mousedown and click. Remember the state from before
  // focus so the first click still opens and the second one closes, even when
  // the field was not focused yet.
  const openAtMouseDownRef = useRef<boolean | null>(null);

  const filteredOptions = searchValue
    ? options.filter((opt) =>
        opt.label.toLowerCase().includes(searchValue.toLowerCase()),
      )
    : options;

  const selectedOption = options.find((opt) => opt.value === value);

  useEffect(() => {
    setActiveIndex(-1);
  }, [searchValue, isOpen]);

  // Decide the side once per open, before paint, so the list never flashes on
  // the wrong side. Measured against the viewport: the scroll container that
  // would clip it sits flush with the viewport bottom in the panel case.
  useLayoutEffect(() => {
    if (!isOpen || !flip) {
      setOpenUp(false);
      return;
    }
    const rect = dropdownRef.current?.getBoundingClientRect();
    if (!rect) return;
    const below = window.innerHeight - rect.bottom;
    setOpenUp(below < 200 && rect.top > below);
  }, [isOpen, flip]);

  useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      const target = e.target as Node;
      if (
        dropdownRef.current &&
        !dropdownRef.current.contains(target) &&
        !portalListRef.current?.contains(target)
      ) {
        setIsOpen(false);
        setSearchValue("");
      }
    };
    if (isOpen) {
      document.addEventListener("mousedown", handleClickOutside);
      return () =>
        document.removeEventListener("mousedown", handleClickOutside);
    }
  }, [isOpen]);

  // Portal mode: measure the input before paint and keep the fixed-position
  // list glued to it while the panel scrolls or the window resizes.
  useLayoutEffect(() => {
    if (!isOpen || !portal) {
      setAnchorRect(null);
      return;
    }
    const update = () => {
      const el = dropdownRef.current;
      if (!el) return;
      const rect = el.getBoundingClientRect();
      setAnchorRect((prev) =>
        prev &&
        prev.left === rect.left &&
        prev.top === rect.top &&
        prev.width === rect.width &&
        prev.bottom === rect.bottom
          ? prev
          : {
              left: rect.left,
              top: rect.top,
              width: rect.width,
              bottom: rect.bottom,
            },
      );
    };
    update();
    window.addEventListener("resize", update);
    document.addEventListener("scroll", update, true);
    return () => {
      window.removeEventListener("resize", update);
      document.removeEventListener("scroll", update, true);
    };
  }, [isOpen, portal]);

  const handleSelect = useCallback(
    (optValue: string) => {
      onChange(optValue);
      setIsOpen(false);
      setSearchValue("");
      openAtMouseDownRef.current = null;
    },
    [onChange],
  );

  /** Click the input to open the list, click again to put it away. */
  const handleInputClick = useCallback(() => {
    const wasOpen = openAtMouseDownRef.current ?? isOpen;
    openAtMouseDownRef.current = null;
    setIsOpen(!wasOpen);
    setSearchValue("");
  }, [isOpen]);

  const handleKeyDown = useCallback(
    (e: React.KeyboardEvent) => {
      if (!isOpen) {
        if (
          e.key === "ArrowDown" ||
          e.key === "ArrowUp" ||
          e.key === "Enter" ||
          e.key === " "
        ) {
          e.preventDefault();
          setIsOpen(true);
          setSearchValue("");
        }
        return;
      }

      switch (e.key) {
        case "ArrowDown":
          e.preventDefault();
          setActiveIndex((prev) =>
            Math.min(prev + 1, filteredOptions.length - 1),
          );
          break;
        case "ArrowUp":
          e.preventDefault();
          setActiveIndex((prev) => Math.max(prev - 1, 0));
          break;
        case "Enter":
          e.preventDefault();
          if (activeIndex >= 0 && activeIndex < filteredOptions.length) {
            handleSelect(filteredOptions[activeIndex].value);
          }
          break;
        case "Escape":
          e.preventDefault();
          setIsOpen(false);
          setSearchValue("");
          break;
        case "Tab":
          setIsOpen(false);
          setSearchValue("");
          break;
      }
    },
    [isOpen, activeIndex, filteredOptions, handleSelect],
  );

  useEffect(() => {
    if (activeIndex >= 0 && listRef.current) {
      const items = listRef.current.querySelectorAll("[role='option']");
      items[activeIndex]?.scrollIntoView({ block: "nearest" });
    }
  }, [activeIndex]);

  const inputClassName = cn(
    size === "md"
      ? "w-full h-8 px-3 pr-8 text-sm border rounded-md bg-background"
      : "w-full h-8 px-3 pr-8 text-xs border rounded-md bg-background",
    "outline-none transition-colors hover:border-brand-border focus-visible:ring-2 focus-visible:ring-ring/40",
    height,
  );

  const iconSize = size === "md" ? "h-3 w-3" : "h-3 w-3";

  // In portal mode the list floats over the viewport, so pick the side from
  // the live rect and cap it to the space that is actually free.
  const spaceBelow = anchorRect ? window.innerHeight - anchorRect.bottom : 0;
  const portalOpenUp =
    portal && anchorRect
      ? spaceBelow < 220 && anchorRect.top > spaceBelow
      : openUp;
  const portalMaxHeight =
    portal && anchorRect
      ? Math.max(
          96,
          Math.min(160, (portalOpenUp ? anchorRect.top : spaceBelow) - 12),
        )
      : undefined;

  const dropdown = (
    <div
      ref={portalListRef}
      role="listbox"
      style={
        portal && anchorRect
          ? {
              position: "fixed",
              left: anchorRect.left,
              width: anchorRect.width,
              top: portalOpenUp ? undefined : anchorRect.bottom + 2,
              bottom: portalOpenUp
                ? window.innerHeight - anchorRect.top + 2
                : undefined,
            }
          : undefined
      }
      onMouseDown={portal ? (e) => e.stopPropagation() : undefined}
      className={cn(
        "border rounded-md bg-popover shadow-lg",
        portal ? "z-[60]" : "absolute z-50 w-full",
        !portal && (openUp ? "bottom-full mb-0.5" : "mt-0.5"),
        listClassName,
      )}
    >
      <ScrollAreaPrimitive.Root className="group/scroll-area relative overflow-hidden">
        <ScrollAreaPrimitive.Viewport
          className={cn("w-full overflow-y-auto px-2 rounded-[inherit]", listMaxHeight)}
          style={portalMaxHeight ? { maxHeight: portalMaxHeight } : undefined}
        >
          <div className="p-0.5" ref={listRef}>
            {filteredOptions.length > 0 ? (
              filteredOptions.map((opt, index) => (
                <button
                  key={opt.value}
                  id={`ss-option-${index}`}
                  role="option"
                  aria-selected={activeIndex === index}
                  onClick={() => handleSelect(opt.value)}
                  onMouseEnter={() => setActiveIndex(index)}
                  className={`w-full px-2 py-1.5 text-xs text-left transition-colors truncate rounded-md ${
                    activeIndex === index
                      ? "bg-brand-soft text-brand"
                      : "hover:bg-brand-soft hover:text-brand"
                  }`}
                >
                  {opt.label}
                </button>
              ))
            ) : (
              <div className="px-2 py-1.5 text-xs text-muted-foreground">
                No options found
              </div>
            )}
          </div>
        </ScrollAreaPrimitive.Viewport>
        <ScrollBar />
      </ScrollAreaPrimitive.Root>
    </div>
  );

  return (
    <div
      className="relative"
      ref={dropdownRef}
      style={width !== undefined ? { width } : undefined}
    >
      <input
        type="text"
        role="combobox"
        aria-expanded={isOpen}
        aria-haspopup="listbox"
        aria-autocomplete="list"
        aria-label={ariaLabel}
        aria-activedescendant={
          activeIndex >= 0 ? `ss-option-${activeIndex}` : undefined
        }
        value={isOpen ? searchValue : selectedOption?.label || ""}
        onChange={(e) => {
          setSearchValue(e.target.value);
          setIsOpen(true);
          openAtMouseDownRef.current = null;
        }}
        // No onFocus opening: focusing the field (autofocus, Tab, restore)
        // must not pop the list. Click toggles, Arrow keys / Enter open.
        onMouseDown={() => {
          openAtMouseDownRef.current = isOpen;
        }}
        onClick={handleInputClick}
        onKeyDown={handleKeyDown}
        placeholder={placeholder}
        className={inputClassName}
      />
      <button
        type="button"
        tabIndex={-1}
        aria-hidden="true"
        onClick={() => {
          setIsOpen(!isOpen);
          setSearchValue("");
          openAtMouseDownRef.current = null;
        }}
        className="group absolute right-1 top-1/2 -translate-y-1/2 p-1 hover:bg-brand-soft rounded transition-colors"
      >
        <ChevronDown
          className={`${iconSize} text-muted-foreground group-hover:text-brand transition-[transform,color] ${isOpen ? "rotate-180" : ""}`}
        />
      </button>
      {isOpen &&
        (portal
          ? anchorRect
            ? createPortal(dropdown, document.body)
            : null
          : dropdown)}
    </div>
  );
}
