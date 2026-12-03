import type { ReactElement } from "react";
import type { IconName } from "../names";
import { LINE_GLYPHS } from "./line";
import { PROTOCOL_GLYPHS } from "./protocols";

export const GLYPHS: Readonly<Record<IconName, ReactElement>> = {
  ...LINE_GLYPHS,
  ...PROTOCOL_GLYPHS,
};
