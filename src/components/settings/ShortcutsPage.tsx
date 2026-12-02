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
import { api, type Keybindings } from "../../api";
import { conflicts, withBinding } from "../../commands/registry";
import { useKeybindings } from "../../queries/settings";
import { attempt } from "../../state/requests";

/** The app menu's keys: fixed, listed so the page names every key. */
export const MENU_KEYS: { title: string; binding: string }[] = [
  { title: "Settings", binding: "Mod+," },
  { title: "Toggle Sidebar", binding: "Mod+\\" },
  { title: "Refresh", binding: "Mod+R" },
  { title: "Full Sync", binding: "Mod+Shift+R" },
  { title: "Close Tab or Window", binding: "Mod+W" },
  { title: "New Tab", binding: "Mod+Shift+T" },
  { title: "Previous Tab", binding: "Mod+Shift+[" },
  { title: "Next Tab", binding: "Mod+Shift+]" },
  { title: "Reopen Closed Tab", binding: "Mod+Alt+T" },
  { title: "Quit Taskboard", binding: "Mod+Q" },
];

/** The scopes in the order the page lists them. */
const SCOPE_ORDER = ["main", "issues", "inbox", "settings"];

const MENU_GROUP = { id: "menu", title: "In the menu", description: "These keys belong to the app menu and can't be changed." };

const menuItem = (key: { title: string; binding: string }): ShortcutItem => ({
  id: `menu-key:${key.title}`,
  title: key.title,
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
function shortcutGroups(commands: readonly PageCommand[], bindings: Keybindings): ShortcutGroup[] {
  const byScope = SCOPE_ORDER.map((scope) => ({
    id: scope,
    title: getPageScope(scope)?.label ?? scope,
    rows: listed(commands)
      .filter((command) => command.scope === scope)
      .map((command) => commandItem(command, bindings)),
  }));
  return [...byScope.filter((group) => group.rows.length > 0), { ...MENU_GROUP, rows: MENU_KEYS.map(menuItem) }];
}

/** What the Settings search finds on the page: every row, by the same id as its anchor. */
export function shortcutRows(commands: readonly PageCommand[]): SettingsRow[] {
  return shortcutGroups(commands, {}).flatMap((group) => group.rows.map((row) => ({ id: row.id, title: row.title })));
}

/** A menu item holds the key, unless it is the command's own default (the sidebar key is the menu's too). */
function menuRefusal(item: ShortcutItem, binding: string): string | undefined {
  const label = chordLabel(binding);
  if (label === chordLabel(item.defaultBinding)) return undefined;
  const menuKey = MENU_KEYS.find((key) => chordLabel(key.binding) === label);
  return menuKey && `${label} belongs to ${menuKey.title} in the menu.`;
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
        groups={shortcutGroups(commands, bindings)}
        holders={(item, binding) => bindingHolders(item.id, binding, bindings)}
        refuse={menuRefusal}
        onChange={save}
      />
    </>
  );
}
