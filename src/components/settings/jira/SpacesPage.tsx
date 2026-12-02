import { useQueryClient } from "@tanstack/react-query";
import { ChevronDown, ChevronRight, ChevronUp } from "lucide-react";
import { useContext } from "react";
import { Group } from "@burrow/ui";
import { api, type SpaceNode } from "../../../api";
import { fail } from "../../../state/store";
import { SIDEBAR_KEY, useSpaces } from "../../../queries/sidebar";
import { SpaceTile } from "../../SpaceTile";
import { OpenSettingsPage } from "../openSettingsPage";
import { SpaceSettings } from "../spaces/SpaceSettings";

/** The tracked Spaces in sidebar order: a row each to open its settings (`spaces/<projectId>`) and move it. */
export function SpacesPage() {
  const client = useQueryClient();
  const open = useContext(OpenSettingsPage);
  const { data: spaces = [] } = useSpaces();

  const move = (space: SpaceNode, position: number) =>
    void api.spaceMove(space.projectId, position).then(
      () => void client.invalidateQueries({ queryKey: SIDEBAR_KEY }),
      (e: unknown) => fail(e, `Could not move ${space.name}`),
    );

  return (
    <Group description="Each tracked project is a Space in the sidebar.">
      {spaces.length === 0 && (
        <div className="settings-row">
          <span className="settings-empty">Track projects under Projects to get Spaces.</span>
        </div>
      )}
      {spaces.map((space, index) => (
        <div key={space.projectId} className="settings-row">
          <button type="button" className="space-settings-toggle" aria-label={`${space.name} settings`} onClick={() => open(`spaces/${space.projectId}`)}>
            <ChevronRight size={14} className="space-settings-chevron" aria-hidden="true" />
            <SpaceTile space={space} size={22} />
            <span className="settings-row__text">
              <span className="settings-row__label">{space.name}</span>
              <span className="settings-row__description">
                <span className="mono">{space.key}</span>
                {space.client ? ` · ${space.client}` : ""}
              </span>
            </span>
          </button>
          <div className="settings-row__control">
            <button type="button" className="icon-btn" aria-label={`Move ${space.name} up`} disabled={index === 0} onClick={() => move(space, index - 1)}>
              <ChevronUp size={14} />
            </button>
            <button type="button" className="icon-btn" aria-label={`Move ${space.name} down`} disabled={index === spaces.length - 1} onClick={() => move(space, index + 1)}>
              <ChevronDown size={14} />
            </button>
          </div>
        </div>
      ))}
    </Group>
  );
}

/** Settings → Spaces → one Space: `id` is its project id, optionally followed by `/<tab>` (`10001/team`). */
export function SpaceDetail({ id }: { id: string }) {
  const [projectId, section] = id.split("/");
  const { data: spaces, isPending } = useSpaces();
  const space = spaces?.find((candidate) => candidate.projectId === projectId);
  if (space) return <SpaceSettings space={space} section={section} />;
  if (isPending) return null;
  return <p className="settings-empty">This Space is not tracked.</p>;
}
