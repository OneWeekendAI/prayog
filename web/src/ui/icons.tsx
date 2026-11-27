import type { JSX } from "solid-js";

const PATHS = {
  play: () => <path d="M6 4l10 6-10 6z" fill="currentColor" stroke="none" />,
  pause: () => <path d="M5 4h3.5v12H5zM11.5 4H15v12h-3.5z" fill="currentColor" stroke="none" />,
  plus: () => <path d="M10 4v12M4 10h12" />,
  trash: () => <path d="M4 6h12M8 6V4h4v2M6 6l1 10h6l1-10M9 9v4M11 9v4" />,
  undo: () => <path d="M8 5L4 9l4 4M4 9h8a4 4 0 010 8h-2" />,
  redo: () => <path d="M12 5l4 4-4 4M16 9H8a4 4 0 000 8h2" />,
  eye: () => <path d="M1.5 10S5 4.5 10 4.5 18.5 10 18.5 10 15 15.5 10 15.5 1.5 10 1.5 10zM10 12.5a2.5 2.5 0 100-5 2.5 2.5 0 000 5z" />,
  eyeOff: () => <path d="M1.5 10S5 4.5 10 4.5 18.5 10 18.5 10 15 15.5 10 15.5 1.5 10 1.5 10zM3 17L17 3" />,
  chevron: () => <path d="M7 4l6 6-6 6" />,
  copy: () => <path d="M7 7h9v10H7zM4 13V3h9" />,
  sun: () => <path d="M10 6.5a3.5 3.5 0 100 7 3.5 3.5 0 000-7zM10 1.5v2M10 16.5v2M1.5 10h2M16.5 10h2M4 4l1.4 1.4M14.6 14.6L16 16M16 4l-1.4 1.4M5.4 14.6L4 16" />,
  moon: () => <path d="M16 12.5A6.5 6.5 0 017.5 4 6.5 6.5 0 1016 12.5z" />,
  code: () => <path d="M7 5L2 10l5 5M13 5l5 5-5 5" />,
  axes: () => <path d="M3 3v14h14M3 10h14" />,
  graph: () => <path d="M2 11c3-8 5-8 8 0s5 8 8 0" />,
  derivative: () => <path d="M2 14c3-8 5-8 8 0M10 14c2-5 4-5 6 0" />,
  point: () => <circle cx="10" cy="10" r="3.5" fill="currentColor" />,
  tangent: () => <path d="M3 15L17 5M10 10m-2 0a2 2 0 104 0 2 2 0 10-4 0" />,
  trace: () => <path d="M2 14c3-8 5-8 8 0M10 14l0 0" stroke-width="3" />,
  text: () => <path d="M4 5h12M10 5v11M7 16h6" />,
  polygon: () => <path d="M10 3l7 5-3 9H6L3 8z" />,
  segment: () => <path d="M4 16L16 4M4 16m-1.5 0a1.5 1.5 0 103 0 1.5 1.5 0 10-3 0M16 4m-1.5 0a1.5 1.5 0 103 0 1.5 1.5 0 10-3 0" />,
  right_angle: () => <path d="M4 3v13h13M4 11h5v5" />,
  reset: () => <path d="M4 10a6 6 0 106-6H6M6 1L3.5 4 6 7" />,
  close: () => <path d="M5 5l10 10M15 5L5 15" />,
  download: () => <path d="M10 3v10M6 9l4 4 4-4M4 16h12" />,
  zoomIn: () => <path d="M8.5 3a5.5 5.5 0 100 11 5.5 5.5 0 000-11zM12.5 12.5L17 17M6.5 8.5h4M8.5 6.5v4" />,
  zoomOut: () => <path d="M8.5 3a5.5 5.5 0 100 11 5.5 5.5 0 000-11zM12.5 12.5L17 17M6.5 8.5h4" />,
  skipPrev: () => <path d="M5 4v12M16 4L7 10l9 6z" fill="currentColor" />,
  skipNext: () => <path d="M15 4v12M4 4l9 6-9 6z" fill="currentColor" />,
  search: () => <path d="M8.5 3a5.5 5.5 0 100 11 5.5 5.5 0 000-11zM12.5 12.5L17 17" />,
  upload: () => <path d="M10 13V3M6 7l4-4 4 4M4 16h12" />,
  icon: () => <path d="M10 3l2.2 4.5 4.8.7-3.5 3.4.8 4.9-4.3-2.3-4.3 2.3.8-4.9L3 8.2l4.8-.7z" />,
  check: () => <path d="M4 10l4 4 8-8" />,
} satisfies Record<string, () => JSX.Element>;

export type IconName = keyof typeof PATHS;
export const ICON_NAMES = Object.keys(PATHS) as IconName[];

/** Inline SVG icon (20x20 grid, currentColor stroke). */
export function Icon(props: { name: IconName; size?: number; title?: string }) {
  return (
    <svg
      class="ui-icon"
      viewBox="0 0 20 20"
      width={props.size ?? 16}
      height={props.size ?? 16}
      fill="none"
      stroke="currentColor"
      stroke-width="1.6"
      stroke-linecap="round"
      stroke-linejoin="round"
      role={props.title ? "img" : undefined}
      aria-label={props.title}
      aria-hidden={props.title ? undefined : "true"}
    >
      {PATHS[props.name]()}
    </svg>
  );
}
