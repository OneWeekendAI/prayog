import "./tokens.css";
import "./ui.css";

export * from "./icons";
export * from "./Button";
export * from "./fields";
export * from "./layout";
export * from "./Dialog";

export type Theme = "dark" | "light";
export function setTheme(t: Theme) {
  document.documentElement.dataset.theme = t;
}
export function getTheme(): Theme {
  return (document.documentElement.dataset.theme as Theme) || "dark";
}
export * from "./Picker";
