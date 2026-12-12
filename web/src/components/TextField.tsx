import { useId } from "react";
import type { InputHTMLAttributes } from "react";
import "./textfield.css";

export interface TextFieldProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "id"> {
  label: string;
  /** A message under the field; it also marks the field as not valid. */
  error?: string;
}

// spec: REQ-WEB-0003
export function TextField({ label, error, disabled, ...rest }: TextFieldProps) {
  const id = useId();
  const state = disabled ? "disabled" : error ? "invalid" : "idle";
  return (
    <div data-ui="textfield" data-state={state}>
      <label htmlFor={id}>{label}</label>
      <input
        {...rest}
        id={id}
        disabled={disabled}
        aria-invalid={error ? true : undefined}
        aria-describedby={error ? `${id}-error` : undefined}
      />
      {error ? (
        <p id={`${id}-error`} data-part="error">
          {error}
        </p>
      ) : null}
    </div>
  );
}
