import {
  bindingHolders,
  bindingOf,
  chordLabel,
  getPageScope,
  ShortcutsPage as BurrowShortcutsPage,
  usePageCommands,
  type PageCommand,
  type SettingsRow,
  type ShortcutGroup,
  type ShortcutItem,
} from "@burrow/ui";
import { api, type Keybindings, type MenuKey } from "../../api";
import { BUS_TWINS } from "../../commands";
import { conflicts, withBinding } from "../../commands/registry";
import { useKeybindings, useMenuKeys } from "../../queries/settings";
import { attempt } from "../../state/requests";

/** The scopes in the order the page lists them. */
const SCOPE_ORDER = ["main", "issues", "inbox", "settings"];

const MENU_GROUP = { id: "menu", title: "In the menu", description: "These keys belong to the app menu and can't be changed." };

/** The menu's keys as the Settings window last loaded them: the search reads its rows outside React. */
let loadedMenuKeys: readonly MenuKey[] = [];

/** The menu's keys, kept for the Settings search too; the Settings window mounts it so search knows them early. */
export function useLoadedMenuKeys(): readonly MenuKey[] {
  const { data } = useMenuKeys();
  if (data) loadedMenuKeys = data;
  return data ?? loadedMenuKeys;
}

/** A menu key the page doesn't list as a command: neither a `page:` item nor a bus command a page command runs. */
const ownKey = (key: MenuKey) => !key.command.startsWith("page:") && !Object.values(BUS_TWINS).includes(key.command);

const menuItem = (key: MenuKey): ShortcutItem => ({
  id: `menu-key:${key.command}`,
  title: key.label,
  binding: key.binding,
  defaultBinding: key.binding,
  fixed: true,
});

const commandItem = (command: PageCommand, bindings: Keybindings): ShortcutItem => ({
  id: command.id,
  title: command.title,
  binding: bindingOf(command.id, bindings),
  defaultBinding: bindingOf(command.id, {}),
});

/** A command with a row of its own: a fallback shares the row of the command it stands in for. */
const listed = (commands: readonly PageCommand[]) => commands.filter((command) => !command.fallbackFor);

/** Every command's key by scope, then the menu's fixed keys. */
function shortcutGroups(commands: readonly PageCommand[], bindings: Keybindings, menuKeys: readonly MenuKey[]): ShortcutGroup[] {
  const byScope = SCOPE_ORDER.map((scope) => ({
    id: scope,
    title: getPageScope(scope)?.label ?? scope,
    rows: listed(commands)
      .filter((command) => command.scope === scope)
      .map((command) => commandItem(command, bindings)),
  }));
  return [...byScope.filter((group) => group.rows.length > 0), { ...MENU_GROUP, rows: menuKeys.filter(ownKey).map(menuItem) }];
}

/** What the Settings search finds on the page: every row, by the same id as its anchor. */
export function shortcutRows(commands: readonly PageCommand[]): SettingsRow[] {
  return shortcutGroups(commands, {}, loadedMenuKeys).flatMap((group) => group.rows.map((row) => ({ id: row.id, title: row.title })));
}

/** A menu item holds the key, unless it is the command's own default (the sidebar key is the menu's too). Bus twins
 *  count: their menu item keeps its key when the page command is rebound. `page:` items don't, as the page's
 *  holders already cover their commands. */
function menuRefusal(menuKeys: readonly MenuKey[], item: ShortcutItem, binding: string): string | undefined {
  const label = chordLabel(binding);
  if (label === chordLabel(item.defaultBinding)) return undefined;
  const menuKey = menuKeys.find((key) => !key.command.startsWith("page:") && chordLabel(key.binding) === label);
  return menuKey && `${label} belongs to ${menuKey.label} in the menu.`;
}

function Conflicts({ bindings }: { bindings: Keybindings }) {
  const clashes = conflicts(bindings);
  if (clashes.length === 0) return null;
  return (
    <div className="shortcut-conflicts" role="alert">
      {clashes.map((clash) => (
        <div key={`${clash.a.id}:${clash.b.id}`}>
          {chordLabel(clash.binding)} is used by both “{clash.a.title}” and “{clash.b.title}”.
        </div>
      ))}
    </div>
  );
}

/** The rebindable keys of Taskboard's windows and the menu's fixed keys; a key another command holds moves only on
 *  Reassign, in one save (ADR 0072). */
export function ShortcutsPage() {
  const { data: bindings = {} } = useKeybindings();
  const commands = usePageCommands();
  const menuKeys = useLoadedMenuKeys();
  const save = (item: ShortcutItem, binding: string | null, takenFrom: string[]) => {
    const command = commands.find((candidate) => candidate.id === item.id);
    if (!command) return;
    const from = commands.filter((candidate) => takenFrom.includes(candidate.id));
    void attempt(api.setKeybindings(withBinding(bindings, command, binding, from)), "Could not save the shortcut");
  };
  return (
    <>
      <Conflicts bindings={bindings} />
      <BurrowShortcutsPage
        groups={shortcutGroups(commands, bindings, menuKeys)}
        holders={(item, binding) => bindingHolders(item.id, binding, bindings)}
        refuse={(item, binding) => menuRefusal(menuKeys, item, binding)}
        onChange={save}
        onRecordingChange={(recording) => void attempt(api.pauseMenuKeys(recording), "Could not rest the menu's shortcuts")}
      />
    </>
  );
}
