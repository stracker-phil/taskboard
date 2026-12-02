import { useId, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { api, type ConnectionView, type TokenExpiry } from "../../../api";
import { SETTINGS_KEYS } from "../../../queries/settings";
import { Group, Row } from "@burrow/ui";
import { FieldError } from "../form";
import { refusalOf } from "../useBusyAction";

function expiryText(expiry: TokenExpiry): string {
  switch (expiry.state) {
    case "soon":
      return expiry.days === 0 ? "Expires today" : `Expires in ${expiry.days} ${expiry.days === 1 ? "day" : "days"}`;
    case "expired":
      return "Expired; create a new token";
    case "fine":
      return "Taskboard warns 14 days ahead.";
  }
}

interface DateFieldProps {
  label: string;
  anchor: string;
  description: string;
  /** The saved date as `YYYY-MM-DD`, empty for none. */
  value: string;
  /** Saves a changed date; a returned message refuses it. */
  onCommit: (date: string) => Promise<string | null>;
}

/** A date row that commits on blur or Return, as @burrow/ui's fields do; Burrow has no date field. */
function DateField({ label, anchor, description, value, onCommit }: DateFieldProps) {
  const id = useId();
  const errorId = `${id}-error`;
  const [draft, setDraft] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const text = draft ?? value;

  const restore = () => {
    setDraft(null);
    setError(null);
  };
  const commit = () => {
    if (draft === null) return;
    if (draft === value) return restore();
    void onCommit(draft).then((refusal) => {
      setError(refusal);
      if (!refusal) setDraft(null);
    });
  };

  return (
    <Row label={label} description={description} anchor={anchor} htmlFor={id}>
      <span className="settings-field">
        <input
          id={id}
          className="input settings-field__input"
          type="date"
          aria-invalid={error ? true : undefined}
          aria-describedby={error ? errorId : undefined}
          value={text}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.nativeEvent.isComposing) return;
            if (e.key === "Enter") commit();
            if (e.key !== "Escape" || draft === null) return;
            // This Escape is the field's; the next one is the window's.
            e.preventDefault();
            e.stopPropagation();
            restore();
          }}
        />
        <FieldError id={errorId} message={error} />
      </span>
    </Row>
  );
}

/** Connection → Token: when the API token runs out; saves on its own, with the rest of the saved connection. */
export function TokenGroup({ view }: { view: ConnectionView }) {
  const client = useQueryClient();
  const { connection } = view;

  const saveExpiry = (date: string) => {
    const input = { siteUrl: connection.siteUrl, email: connection.email, tokenKind: connection.tokenKind, tokenExpires: date || null, cloudId: null };
    return api.connectionSave(input, null).then(
      (next) => {
        client.setQueryData(SETTINGS_KEYS.connection, next);
        return null;
      },
      (e: unknown) => refusalOf(e, "Could not save the expiry date"),
    );
  };

  return (
    <Group title="Token" anchor="token">
      <DateField label="Expires on" anchor="token-expires" description={expiryText(view.expiry)} value={connection.tokenExpires ?? ""} onCommit={saveExpiry} />
    </Group>
  );
}
