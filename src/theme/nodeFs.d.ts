// Minimal typing for the Node APIs the style tests need (no @types/node in the project).
declare module "node:fs" {
  export function readFileSync(path: string, encoding: "utf8"): string;
  export function readdirSync(path: string): string[];
}
