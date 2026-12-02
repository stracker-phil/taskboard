/** The parts of a Settings form that saves with its own button; fields that save on their own are @burrow/ui's. */
import { useId, type ReactNode } from "react";
import { Row } from "@burrow/ui";

export function FieldError({ id, message }: { id: string; message?: string | null }) {
  if (!message) return null;
  return (
    <span id={id} className="settings-field__error" role="alert">
      {message}
    </span>
  );
}

interface FormFieldProps {
  label: string;
  /** Its id in the page's `rows`, for the search. */
  anchor?: string;
  description?: ReactNode;
  placeholder?: string;
  value: string;
  onChange: (value: string) => void;
  type?: "text" | "email" | "password";
  /** Room for a URL. */
  wide?: boolean;
  /** Machine text: an id. */
  mono?: boolean;
  autoComplete?: string;
  /** Rust's message for this field. */
  error?: string | null;
}

/** A form's field: every keystroke goes to `onChange`, the form's Save button saves. */
export function FormField({ label, anchor, description, placeholder, value, onChange, type = "text", wide, mono, autoComplete, error }: FormFieldProps) {
  const id = useId();
  const errorId = `${id}-error`;
  const className = ["input", "settings-field__input", wide && "settings-field__input--wide", mono && "input--mono"].filter(Boolean).join(" ");
  return (
    <Row label={label} description={description} anchor={anchor} htmlFor={id}>
      <span className="settings-field">
        <input
          id={id}
          className={className}
          type={type}
          placeholder={placeholder}
          autoComplete={autoComplete}
          spellCheck={false}
          aria-invalid={error ? true : undefined}
          aria-describedby={error ? errorId : undefined}
          value={value}
          onChange={(e) => onChange(e.target.value)}
        />
        <FieldError id={errorId} message={error} />
      </span>
    </Row>
  );
}

/** A form's buttons and its result line, in a row without a label. */
export function ControlRow({ children }: { children: ReactNode }) {
  return <div className="settings-row control-row">{children}</div>;
}
