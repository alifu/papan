import { describe, expect, it } from "vitest";
import { variablesSetBy } from "./scriptVariables";

describe("variablesSetBy", () => {
  it.each([
    ['pm.environment.set("token", data.token);', ["token"]],
    ["pm.collectionVariables.set('a', 1)\npm.globals.set(`b`, 2)", ["a", "b"]],
    ['pm.environment.set("x", 1); pm.environment.set("x", 2)', ["x"]],
    ['pm.environment.get("x")', []],
    ['// pm.environment.set("off", 1)', []],
    ["", []],
  ])("reads %j", (script, expected) => {
    expect(variablesSetBy(script)).toEqual(expected);
  });
});
