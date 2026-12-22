import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { listPageCommands } from "@burrow/ui";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { BUS_TWINS, installCommands } from ".";

const source = readFileSync(resolve(process.cwd(), "src-tauri/src/menu/items.rs"), "utf8").split("#[cfg(test)]")[0];

/** The command ids written as constants, such as the palette's. */
const constants = new Map([...source.matchAll(/const (\w+): &str = "([^"]*)";/g)].map((m) => [m[1], m[2]]));

/** `item(…)`, `plain(…)`, `Item::new(…)` and the tuples of the LAYOUTS table, each starting its line. */
const ITEM = /(?:\bitem|\bplain|\bItem::new|^[ \t]*)\(\s*"([^"]*)",\s*(?:"([^"]*)"|([A-Z_]+))/gm;

const twinOf = new Map(Object.entries(BUS_TWINS).map(([id, bus]) => [bus, id]));

/** Each menu item that is a page command too, as `[command id, label]`. */
const items = [...source.matchAll(ITEM)].flatMap(([, label, literal, constant]): [string, string][] => {
  const command = literal ?? constants.get(constant) ?? "";
  const id = command.startsWith("page:") ? command.slice("page:".length) : twinOf.get(command);
  // The view items carry the views' names.
  return id === undefined || id.startsWith("view.select.") ? [] : [[id, label]];
});

beforeEach(() => {
  installCommands("main");
});

describe("menu and page command titles", () => {
  it("finds the menu items it compares", () => {
    expect(items.length).toBeGreaterThan(40);
  });

  it("titles every page command that is a menu item with the item's label", () => {
    const titles = new Map(listPageCommands().map((command) => [command.id, command.title]));

    expect(items.map(([id]) => [id, titles.get(id)])).toEqual(items);
  });
});
