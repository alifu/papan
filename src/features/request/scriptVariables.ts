const SET_CALL = /pm\.(?:environment|collectionVariables|globals|variables)\.set\(\s*(["'`])([^"'`]+)\1/g;

/** Names of the variables a script sets, as far as literal names in uncommented lines tell. */
export function variablesSetBy(script: string): readonly string[] {
  const code = script
    .split("\n")
    .filter((line) => !line.trimStart().startsWith("//"))
    .join("\n");
  return [...new Set([...code.matchAll(SET_CALL)].map((match) => match[2]))];
}
