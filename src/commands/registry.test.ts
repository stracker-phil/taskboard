import { beforeEach, describe, expect, it } from "vitest";
import { registerPageCommands, registerPageScope, setBindingOverrides } from "@burrow/ui";
import { conflicts, type Command } from "./registry";

const command = (id: string, scope: string, defaultBinding?: string): Command => ({ id, title: id, scope, defaultBinding, run: () => {} });

beforeEach(() => {
  registerPageScope({ id: "test.left", parent: "main", label: "Left", isActive: () => true });
  registerPageScope({ id: "test.right", parent: "main", label: "Right", isActive: () => true });
});

describe("conflicts", () => {
  it("reports two commands with the same binding in the same scope", () => {
    registerPageCommands([command("a", "main", "Mod+K"), command("b", "main", "mod+k")]);

    const found = conflicts();

    expect(found.map((c) => [c.binding, c.a.id, c.b.id])).toEqual([["Mod+K", "a", "b"]]);
  });

  it("reports a command in a parent scope against one in a child scope", () => {
    registerPageCommands([command("a", "main", "Mod+K"), command("b", "test.left", "Mod+K")]);

    expect(conflicts()).toHaveLength(1);
  });

  it("does not report the same binding in sibling scopes", () => {
    registerPageCommands([command("a", "test.left", "Mod+K"), command("b", "test.right", "Mod+K")]);

    expect(conflicts()).toEqual([]);
  });

  it("does not report the keys the issue list and the inbox share", () => {
    registerPageCommands([command("a", "issues", "J"), command("b", "inbox", "J")]);

    expect(conflicts()).toEqual([]);
  });

  it("does not report different bindings", () => {
    registerPageCommands([command("a", "main", "Mod+K"), command("b", "main", "Mod+J")]);

    expect(conflicts()).toEqual([]);
  });

  it("counts the overrides passed in", () => {
    registerPageCommands([command("a", "main", "Mod+K"), command("b", "main", "Mod+J")]);

    const found = conflicts({ b: "Mod+K" });

    expect(found.map((c) => [c.binding, c.a.id, c.b.id])).toEqual([["Mod+K", "a", "b"]]);
  });

  it("drops a conflict when an override unbinds one command", () => {
    registerPageCommands([command("a", "main", "Mod+K"), command("b", "main", "Mod+K")]);

    expect(conflicts({ b: null })).toEqual([]);
  });

  it("uses the saved overrides when none are passed", () => {
    registerPageCommands([command("a", "main", "Mod+K"), command("b", "main", "Mod+J")]);
    setBindingOverrides({ b: "Mod+K" });

    expect(conflicts()).toHaveLength(1);
  });

  it("reads a saved override in another spelling as the same key", () => {
    registerPageCommands([command("a", "main", "Mod+Shift+K"), command("b", "main", "Mod+J")]);
    setBindingOverrides({ b: "shift+mod+k" });

    expect(conflicts().map((c) => c.binding)).toEqual(["Mod+Shift+K"]);
  });
});
