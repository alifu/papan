import { defineConfig } from "@playwright/test";
import base from "./playwright.config";

/** The Phase 6 click-through: slow, so it stays out of the normal browser tests. */
export default defineConfig({
  ...base,
  testDir: "e2e/qa",
  testIgnore: [],
  retries: 0,
  reporter: "line",
  outputDir: "test-results-qa/traces",
});
