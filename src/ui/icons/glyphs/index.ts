import type { ReactElement } from "react";
import type { IconName } from "../names";
import { LINE_GLYPHS } from "./line";

export const GLYPHS: Readonly<Record<IconName, ReactElement>> = {
  ...LINE_GLYPHS,
};
