/** A Space's name, icon, color and client label: the Spaces settings page and the sidebar's client label popover. */
import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Row, TextField, useOverlay } from "@burrow/ui";
import { api, type SpaceNode, type SpaceUpdate } from "../api";
import { SIDEBAR_KEY } from "../queries/sidebar";
import { FieldError } from "./settings/form";
import { refusalOf } from "./settings/useBusyAction";
import { LookEditor } from "./look/LookEditor";
import type { Look } from "./look/Tile";
import { spaceUpdateOf } from "./spaceUpdates";

/** Saves one field with the others as they are; a save answers with Rust's refusal, if any. */
function useSpaceUpdate(space: SpaceNode) {
  const client = useQueryClient();
  const [lookError, setLookError] = useState<string | null>(null);
  const projectName = space.projectName;
  const current = spaceUpdateOf(space);

  const saveUpdate = (update: SpaceUpdate) =>
    api.spaceUpdate(space.projectId, update).then(
      () => {
        void client.invalidateQueries({ queryKey: SIDEBAR_KEY });
        return null;
      },
      (e: unknown) => refusalOf(e, `Could not change ${space.name}`),
    );
  const save = (field: keyof SpaceUpdate, value: string | null) => saveUpdate({ ...current, [field]: value?.trim() || null });
  const saveLook = (look: Look) => {
    setLookError(null);
    void saveUpdate({ ...current, icon: look.icon, color: look.color }).then(setLookError);
  };
  return { current, projectName, lookError, save, saveLook };
}

/** The fields of a Space, or only its client label; each saves on its own (text on blur or ↩, the icon and color
 *  on click). */
export function SpaceFields({ space, clientOnly = false }: { space: SpaceNode; clientOnly?: boolean }) {
  const { current, projectName, lookError, save, saveLook } = useSpaceUpdate(space);
  return (
    <div className="space-fields">
      {!clientOnly && (
        <TextField
          label="Name"
          description="Empty uses the Jira project's name."
          placeholder={projectName ?? space.name}
          value={current.name ?? ""}
          onCommit={(v) => save("name", v)}
        />
      )}
      {!clientOnly && (
        <Row label="Icon and color">
          <div className="settings-field">
            <LookEditor look={{ icon: current.icon, color: current.color ?? "1" }} fallback={space.name.charAt(0)} onChange={saveLook} />
            <FieldError id={`space-${space.projectId}-icon-error`} message={lookError} />
          </div>
        </Row>
      )}
      <TextField
        label="Client"
        description="Empty marks the Space as internal."
        placeholder="Internal"
        value={current.client ?? ""}
        onCommit={(v) => save("client", v)}
      />
    </div>
  );
}

/** The sidebar's popover for a Space's client label. Esc, Done or a click outside close it; a field being edited saves
 *  first. */
export function SpacePopover({ space, onClose }: { space: SpaceNode; onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useOverlay("popover", ref);
  const titleId = useId();
  const onCloseRef = useRef(onClose);
  useEffect(() => {
    onCloseRef.current = onClose;
  });

  useEffect(() => {
    ref.current?.querySelector<HTMLElement>("input, button")?.focus();
    const close = () => {
      // Blurring commits the field being edited.
      if (ref.current?.contains(document.activeElement)) (document.activeElement as HTMLElement).blur();
      onCloseRef.current();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      close();
    };
    const onPointer = (e: MouseEvent) => {
      if (!ref.current?.contains(e.target as Node)) close();
    };
    window.addEventListener("keydown", onKey, true);
    document.addEventListener("mousedown", onPointer, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      document.removeEventListener("mousedown", onPointer, true);
    };
  }, []);

  return createPortal(
    <div ref={ref} className="space-popover" role="dialog" aria-labelledby={titleId}>
      <h2 id={titleId}>Client label</h2>
      <SpaceFields space={space} clientOnly />
      <div className="space-popover-actions">
        <button type="button" className="btn btn--primary" onClick={onClose}>
          Done
        </button>
      </div>
    </div>,
    document.body,
  );
}
