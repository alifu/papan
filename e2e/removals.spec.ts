import { expect, test } from "@playwright/test";
import { mockTauri } from "./tauriMock";

test.describe("pending removals", () => {
  test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => window.localStorage.setItem("e2e.removals", "1"));
    await mockTauri(page);
    await page.goto("/");
  });

  test("moves only the selected item to the Trash", async ({ page }) => {
    await page.getByRole("treeitem", { name: "Demo API", exact: true }).click();
    await page.getByRole("button", { name: "Pending removals (1)" }).click();
    const dialog = page.getByRole("dialog", { name: "Pending removals" });
    const trash = dialog.getByRole("button", { name: "Move to Trash" });
    await expect(trash).toBeDisabled();

    await expect(dialog.getByText("/work/demo/requests/health.http.yaml")).toBeVisible();
    await dialog.getByRole("checkbox", { name: /Health/ }).check();
    await trash.click();

    await expect(dialog.getByText("Nothing is pending.")).toBeVisible();
    await dialog.getByRole("button", { name: "Close" }).click();
    await expect(page.getByRole("button", { name: /Pending removals/ })).toHaveCount(0);
  });
});
