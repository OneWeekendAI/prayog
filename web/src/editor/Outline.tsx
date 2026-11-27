import { For } from "solid-js";
import { IconButton, Menu, type IconName } from "../ui";
import type { Schema } from "./schema";
import type { EditorStore } from "./store";
import { displayNames } from "./names";
import type { FieldErrors } from "./errors";

const KIND_ICON: Record<string, IconName> = {
  axes: "axes", graph: "graph", derivative_graph: "derivative", point: "point", tangent: "tangent", trace: "trace", text: "text", math: "text", polygon: "polygon", segment: "segment", right_angle: "right_angle", icon: "icon",
};
export const kindIcon = (k: string): IconName => KIND_ICON[k] ?? "point";

export function Outline(props: { store: EditorStore; schema: Schema; errors: FieldErrors; time: () => number; onAddIcon?: () => void }) {
  const s = props.store;
  const names = () => displayNames(s.state.scene);
  const nm = (id: string) => names()[id] ?? id;
  return (
    <nav class="outline" aria-label="Outline">
      <div class="panel-head">
        <span>Objects</span>
        <Menu
          label="Add object"
          icon="plus"
          size="sm"
          items={Object.entries(props.schema.objects).map(([id, k]) => ({ id, label: k.label, icon: kindIcon(id) }))}
          onSelect={(kind) => (kind === "icon" && props.onAddIcon ? props.onAddIcon() : s.addObject(props.schema, kind, +props.time().toFixed(2)))}
        />
      </div>
      <ul class="outline-list">
        <li>
          <button type="button" class="outline-row scene-row" aria-current={s.state.selection.type === "scene"} onClick={() => s.select({ type: "scene" })}>
            Scene settings
          </button>
        </li>
        <For each={s.state.scene.objects}>
          {(o) => {
            const selected = () => s.state.selection.type === "object" && (s.state.selection as { id: string }).id === o.id;
            const hidden = () => s.state.hidden.includes(o.id);
            return (
              <li class={`outline-item ${selected() ? "selected" : ""} ${props.errors.objects[o.id] ? "has-error" : ""}`} data-object={o.id}>
                <button type="button" class="outline-row" aria-current={selected()} onClick={() => s.select({ type: "object", id: o.id })}>
                  <KindGlyph kind={o.type} />
                  <span class="outline-name">{nm(o.id)}</span>
                </button>
                <IconButton icon={hidden() ? "eyeOff" : "eye"} label={`${hidden() ? "Show" : "Hide"} ${nm(o.id)}`} size="sm" pressed={hidden()} onClick={() => s.toggleHidden(o.id)} />
                <IconButton icon="copy" label={`Duplicate ${nm(o.id)}`} size="sm" onClick={() => s.duplicateObject(o.id)} />
                <IconButton icon="trash" label={`Delete ${nm(o.id)}`} size="sm" onClick={() => s.deleteObject(o.id)} />
              </li>
            );
          }}
        </For>
      </ul>
    </nav>
  );
}

import { Icon } from "../ui";
function KindGlyph(props: { kind: string }) {
  return <Icon name={kindIcon(props.kind)} />;
}
