import { Show, splitProps, type JSX } from "solid-js";
import { Icon, type IconName } from "./icons";

export type ButtonProps = Omit<JSX.ButtonHTMLAttributes<HTMLButtonElement>, "children"> & {
  variant?: "primary" | "secondary" | "ghost" | "danger";
  size?: "sm" | "md";
  icon?: IconName;
  loading?: boolean;
  children?: JSX.Element;
};

export function Button(props: ButtonProps) {
  const [p, rest] = splitProps(props, ["variant", "size", "icon", "loading", "children", "class", "disabled"]);
  return (
    <button
      type="button"
      {...rest}
      class={`ui-btn ${p.variant ?? "secondary"} ${p.size ?? "md"} ${p.class ?? ""}`}
      disabled={p.disabled || p.loading}
      aria-busy={p.loading ? "true" : undefined}
    >
      <Show when={p.loading} fallback={p.icon && <Icon name={p.icon} />}>
        <span class="ui-spinner" aria-hidden="true" />
      </Show>
      {p.children}
    </button>
  );
}

export type IconButtonProps = Omit<JSX.ButtonHTMLAttributes<HTMLButtonElement>, "children"> & {
  icon: IconName;
  /** Required accessible name (also used as tooltip). */
  label: string;
  size?: "sm" | "md";
  variant?: "secondary" | "ghost";
  pressed?: boolean;
};

export function IconButton(props: IconButtonProps) {
  const [p, rest] = splitProps(props, ["icon", "label", "size", "variant", "pressed", "class"]);
  return (
    <button
      type="button"
      title={p.label}
      {...rest}
      aria-label={p.label}
      aria-pressed={p.pressed === undefined ? undefined : p.pressed}
      class={`ui-iconbtn ${p.variant ?? "ghost"} ${p.size ?? "md"} ${p.class ?? ""}`}
    >
      <Icon name={p.icon} />
    </button>
  );
}
