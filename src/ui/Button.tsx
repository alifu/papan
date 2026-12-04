import type { ButtonHTMLAttributes } from "react";
import { Icon, type IconName } from "./icons";

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  readonly icon?: IconName;
  readonly label?: string;
  readonly pressed?: boolean;
  /** "primary" is the one main action of a view. */
  readonly variant?: "default" | "primary";
}

/** Push button. Icon-only buttons must pass `aria-label`. */
export function Button({
  icon,
  label,
  pressed,
  variant = "default",
  className,
  type = "button",
  ...rest
}: ButtonProps) {
  const classes = ["btn", variant === "primary" && "btn-primary", icon && !label && "btn-icon", className]
    .filter(Boolean)
    .join(" ");
  return (
    <button
      type={type}
      className={classes}
      aria-pressed={pressed}
      {...rest}
    >
      {icon ? <Icon name={icon} /> : null}
      {label ? <span className="btn-label">{label}</span> : null}
    </button>
  );
}
