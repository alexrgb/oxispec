import type { ButtonHTMLAttributes, ReactNode } from "react";
import "./button.css";

export type ButtonVariant = "primary" | "secondary" | "quiet";

export interface ButtonProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "children"> {
  variant?: ButtonVariant;
  /** For a button that is one of a group, or a switch: whether it is on. */
  pressed?: boolean;
  children: ReactNode;
}

// spec: REQ-WEB-0003
export function Button({ variant = "secondary", pressed, disabled, children, ...rest }: ButtonProps) {
  const state = disabled ? "disabled" : pressed ? "pressed" : "idle";
  return (
    <button
      {...rest}
      type={rest.type ?? "button"}
      disabled={disabled}
      aria-pressed={pressed}
      data-ui="button"
      data-variant={variant}
      data-state={state}
    >
      {children}
    </button>
  );
}
