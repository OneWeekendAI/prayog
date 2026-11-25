import { fireEvent, render, screen } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { describe, expect, it } from "vitest";
import { NumberField } from "./index";

function setup(props: { step?: number; min?: number; max?: number; value?: number } = {}) {
  const calls: (number | undefined)[] = [];
  const [v, setV] = createSignal<number | undefined>(props.value ?? 5);
  render(() => (
    <NumberField label="Amount" value={v()} step={props.step} min={props.min} max={props.max} onChange={(n) => { calls.push(n); setV(n); }} />
  ));
  return { input: screen.getByLabelText("Amount") as HTMLInputElement, calls, label: screen.getByText("Amount") };
}

describe("NumberField", () => {
  it("ArrowUp/ArrowDown step by step", () => {
    const { input, calls } = setup({ step: 0.5 });
    fireEvent.keyDown(input, { key: "ArrowUp" });
    fireEvent.keyDown(input, { key: "ArrowDown" });
    fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(calls).toEqual([5.5, 5, 4.5]);
  });

  it("Shift multiplies the step by 10", () => {
    const { input, calls } = setup({ step: 1 });
    fireEvent.keyDown(input, { key: "ArrowUp", shiftKey: true });
    expect(calls).toEqual([15]);
  });

  it("clamps keyboard steps and typed values to min/max", () => {
    const { input, calls } = setup({ step: 1, min: 0, max: 10, value: 9 });
    fireEvent.keyDown(input, { key: "ArrowUp", shiftKey: true });
    expect(calls.at(-1)).toBe(10);
    fireEvent.input(input, { target: { value: "-40" } });
    fireEvent.blur(input);
    expect(calls.at(-1)).toBe(0);
    expect(input.value).toBe("0");
  });

  it("avoids floating point noise", () => {
    const { input, calls } = setup({ step: 0.1, value: 0.2 });
    fireEvent.keyDown(input, { key: "ArrowUp" });
    expect(calls).toEqual([0.3]);
  });

  it("rejects non-numeric text and restores the value", () => {
    const { input, calls } = setup();
    fireEvent.input(input, { target: { value: "abc" } });
    fireEvent.blur(input);
    expect(calls).toEqual([]);
    expect(input.value).toBe("5");
  });

  it("scrubs when the label is dragged horizontally", () => {
    const { calls, label } = setup({ step: 1, value: 5 });
    fireEvent.pointerDown(label, { clientX: 100, pointerId: 1, buttons: 1 });
    fireEvent.pointerMove(label, { clientX: 120, pointerId: 1, buttons: 1 });
    expect(calls.at(-1)).toBe(10);
  });
});
