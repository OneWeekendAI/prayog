import { createSignal, For, type JSX } from "solid-js";
import {
  Button, ColorField, Dialog, ProgressBar, ExprField, Field, Icon, ICON_NAMES, IconButton, Menu, NumberField, RangeField, Section, SegmentedControl,
  Select, Slider, Switch, Tabs, TextField, Toaster, toast, Tooltip, getTheme, setTheme,
} from "./index";

const Row = (p: { title: string; children: JSX.Element }) => (
  <div style={{ display: "flex", "flex-direction": "column", gap: "var(--space-3)" }}>
    <h3 style={{ margin: 0, "font-size": "var(--fs-sm)", color: "var(--text-faint)" }}>{p.title}</h3>
    <div style={{ display: "flex", "flex-wrap": "wrap", gap: "var(--space-4)", "align-items": "flex-end" }}>{p.children}</div>
  </div>
);
const Cell = (p: { children: JSX.Element }) => <div style={{ width: "230px" }}>{p.children}</div>;

const demoValidate = (s: string) => (s.includes("(") && !s.includes(")") ? "Missing closing bracket" : "");

/** Living style guide: every component in every state. Open with ?gallery. */
export default function Gallery() {
  const [n, setN] = createSignal(3);
  const [sl, setSl] = createSignal(40);
  const [rg, setRg] = createSignal<[number, number]>([-2, 2]);
  const [sel, setSel] = createSignal("b");
  const [seg, setSeg] = createSignal("one");
  const [sw, setSw] = createSignal(true);
  const [col, setCol] = createSignal<string | undefined>("#58c4dd");
  const [ex, setEx] = createSignal("sin(x");
  const [tab, setTab] = createSignal("a");
  const [theme, setT] = createSignal(getTheme());
  const [loading, setLoading] = createSignal(false);
  const [dlg, setDlg] = createSignal(false);
  const opts = [{ value: "a", label: "Alpha" }, { value: "b", label: "Beta" }, { value: "c", label: "Gamma" }];
  return (
    <div class="ui-text" style={{ background: "var(--bg-app)", "min-height": "100%", padding: "var(--space-6)", display: "flex", "flex-direction": "column", gap: "var(--space-6)" }} data-testid="gallery">
      <div class="ui-row">
        <h1 style={{ margin: 0, "font-size": "var(--fs-2xl)", flex: 1 }}>Prayog UI kit</h1>
        <IconButton icon={theme() === "dark" ? "sun" : "moon"} label="Toggle theme" variant="secondary" onClick={() => { const t = theme() === "dark" ? "light" : "dark"; setTheme(t); setT(t); }} />
      </div>

      <Row title="Button: variants x sizes">
        <For each={["primary", "secondary", "ghost", "danger"] as const}>
          {(v) => (<><Button variant={v}>{v}</Button><Button variant={v} size="sm">{v} sm</Button></>)}
        </For>
      </Row>
      <Row title="Button: icon, disabled, loading">
        <Button icon="plus" variant="primary">With icon</Button>
        <Button disabled>Disabled</Button>
        <Button loading={loading()} onClick={() => { setLoading(true); setTimeout(() => setLoading(false), 1200); }}>Click to load</Button>
        <Button loading>Loading</Button>
      </Row>
      <Row title="IconButton and icon set">
        <For each={ICON_NAMES}>{(i) => <IconButton icon={i} label={i} />}</For>
        <IconButton icon="eye" label="pressed" pressed variant="secondary" />
        <IconButton icon="trash" label="disabled" disabled />
        <Icon name="play" size={28} />
      </Row>
      <Row title="Field wrapper: plain / hint / error">
        <Cell><Field label="Plain"><input class="ui-input" /></Field></Cell>
        <Cell><Field label="With hint" hint="Helpful text"><input class="ui-input" /></Field></Cell>
        <Cell><Field label="With error" error="Something is wrong"><input class="ui-input" /></Field></Cell>
      </Row>
      <Row title="TextField">
        <Cell><TextField label="Normal" value="Hello" onChange={() => {}} /></Cell>
        <Cell><TextField label="Disabled" value="Locked" onChange={() => {}} disabled /></Cell>
        <Cell><TextField label="Error" value="" error="Required" onChange={() => {}} /></Cell>
      </Row>
      <Row title="NumberField (drag the label, arrows, Shift x10)">
        <Cell><NumberField label="Scrub me" value={n()} onChange={(v) => setN(v ?? 0)} step={0.5} min={-10} max={10} hint="-10 to 10" /></Cell>
        <Cell><NumberField label="Optional" value={undefined} allowEmpty placeholder="default" onChange={() => {}} /></Cell>
        <Cell><NumberField label="Error" value={1} error="Must be larger" onChange={() => {}} /></Cell>
        <Cell><NumberField label="Disabled" value={5} disabled onChange={() => {}} /></Cell>
      </Row>
      <Row title="Slider / RangeField">
        <Cell><Slider label="Opacity" value={sl()} onChange={setSl} min={0} max={100} /></Cell>
        <Cell><RangeField label="X range" value={rg()} onChange={setRg} step={0.5} hint="Smallest to largest" /></Cell>
      </Row>
      <Row title="Select / SegmentedControl / Switch">
        <Cell><Select label="Choose" value={sel()} options={opts} onChange={setSel} /></Cell>
        <Cell><Select label="Disabled" value="a" options={opts} onChange={() => {}} disabled /></Cell>
        <SegmentedControl label="Mode" value={seg()} options={[{ value: "one", label: "One" }, { value: "two", label: "Two" }, { value: "three", label: "Three" }]} onChange={setSeg} />
        <Switch label="Enabled" checked={sw()} onChange={setSw} />
        <Switch label="Off" checked={false} onChange={() => {}} />
        <Switch label="Disabled" checked disabled onChange={() => {}} />
      </Row>
      <Row title="ColorField / ExprField">
        <Cell><ColorField label="Colour" value={col()} allowEmpty onChange={setCol} /></Cell>
        <Cell><ExprField label="Formula (invalid)" value={ex()} onChange={setEx} validate={demoValidate} hint="Try closing the bracket" /></Cell>
        <Cell><ExprField label="Formula (valid)" value="x^2" onChange={() => {}} validate={demoValidate} /></Cell>
      </Row>
      <Row title="Section / Tabs / Tooltip / Menu / Toast">
        <div style={{ width: "260px", border: "1px solid var(--border)", "border-radius": "var(--radius-md)" }}>
          <Section title="Open section"><span>Body content</span></Section>
          <Section title="Closed section" defaultOpen={false}><span>Hidden</span></Section>
        </div>
        <div style={{ width: "260px" }}>
          <Tabs tabs={[{ id: "a", label: "First" }, { id: "b", label: "Second" }]} value={tab()} onChange={setTab} label="Demo tabs" />
          <p style={{ color: "var(--text-muted)" }}>Tab {tab()} selected</p>
        </div>
        <Tooltip text="Hover or focus me"><Button>Tooltip</Button></Tooltip>
        <Menu label="Add object" icon="plus" items={[{ id: "graph", label: "Graph", icon: "graph" }, { id: "text", label: "Text", icon: "text" }, { id: "x", label: "Disabled", disabled: true }]} onSelect={(id) => toast(`Picked ${id}`, "success")} />
        <Button onClick={() => toast("Saved", "success")}>Success toast</Button>
        <Button onClick={() => toast("Something failed", "error")}>Error toast</Button>
        <Button onClick={() => toast("Just so you know")}>Info toast</Button>
      </Row>
      <Row title="ProgressBar: determinate and indeterminate">
        <Cell><ProgressBar label="Demo progress" value={0.4} detail="144 / 360 frames, about 12s left" /></Cell>
        <Cell><ProgressBar label="Waiting" /></Cell>
      </Row>
      <Row title="Dialog">
        <Button onClick={() => setDlg(true)}>Open dialog</Button>
      </Row>
      <Dialog open={dlg()} title="Example dialog" onClose={() => setDlg(false)} footer={<><Button onClick={() => setDlg(false)}>Cancel</Button><Button variant="primary" onClick={() => setDlg(false)}>OK</Button></>}>
        <p style={{ margin: 0 }}>Focus stays inside; Escape or the close button dismisses it.</p>
      </Dialog>
      <Toaster />
    </div>
  );
}
