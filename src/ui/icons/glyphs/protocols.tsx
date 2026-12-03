import type { ReactElement } from "react";
import type { IconName } from "../names";

const BLUE = "#2F6FD0";
const ORANGE = "#D2691E";
const PURPLE = "#7E57C2";
const TEAL = "#00838F";
const PINK = "#C2185B";
const LIGHT_BLUE = "#A6CAF0";
const WHITE = "#FFFFFF";

const HEX_POINTS = "8,2.5 13,5.25 13,10.75 8,13.5 3,10.75 3,5.25";

export const PROTOCOL_GLYPHS = {
  "request-http": (
    <g fill="none" strokeWidth="1" stroke={BLUE}>
      <circle cx="8" cy="8" r="6.5" fill={LIGHT_BLUE} />
      <ellipse cx="8" cy="8" rx="3" ry="6.5" />
      <path d="M1.5 8 H14.5" />
    </g>
  ),
  "request-graphql": (
    <g strokeWidth="1" stroke={PINK}>
      <polygon points={HEX_POINTS} fill={WHITE} />
      <g fill={PINK}>
        <circle cx="8" cy="2.5" r="1.5" />
        <circle cx="13" cy="5.25" r="1.5" />
        <circle cx="13" cy="10.75" r="1.5" />
        <circle cx="8" cy="13.5" r="1.5" />
        <circle cx="3" cy="10.75" r="1.5" />
        <circle cx="3" cy="5.25" r="1.5" />
      </g>
    </g>
  ),
  "request-grpc": (
    <g strokeWidth="1" stroke={TEAL}>
      <rect x="2" y="2" width="12" height="3" fill={LIGHT_BLUE} />
      <rect x="2" y="11" width="12" height="3" fill={LIGHT_BLUE} />
      <path d="M6 6.5 L8 8.5 L10 6.5" fill="none" strokeWidth="1.5" strokeLinejoin="round" />
      <path d="M6 9.5 L8 11.5 L10 9.5" fill="none" strokeWidth="1.5" strokeLinejoin="round" />
    </g>
  ),
  "request-soap": (
    <g strokeWidth="1" stroke={PURPLE} strokeLinejoin="round">
      <rect x="1.5" y="3.5" width="13" height="9" fill={WHITE} />
      <path d="M1.5 3.5 L8 9 L14.5 3.5" fill="none" />
      <path d="M6.5 4.5 L5 6 L6.5 7.5" fill="none" />
      <path d="M9.5 4.5 L11 6 L9.5 7.5" fill="none" />
    </g>
  ),
  "request-ws": (
    <g fill="none" strokeWidth="1.5" stroke={ORANGE}>
      <path d="M2 5.5 H11" />
      <path d="M5 10.5 H14" />
      <polygon points="14,5.5 10.5,3 10.5,8" fill={ORANGE} strokeWidth="1" />
      <polygon points="2,10.5 5.5,8 5.5,13" fill={ORANGE} strokeWidth="1" />
    </g>
  ),
} satisfies Partial<Record<IconName, ReactElement>>;
