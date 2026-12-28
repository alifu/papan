import { expect, test } from "@playwright/test";
import { mockTauri } from "./tauriMock";

test("a collection can be made add-only and back", async ({ page }) => {
  await mockTauri(page);
  await page.goto("/");
  const row = page.getByRole("treeitem", { name: "Demo API", exact: true });
  const pick = async (item: string) => {
    await row.hover();
    await page.getByRole("menuitem", { name: "Actions for Demo API", exact: true }).click();
    await page.getByRole("menuitem", { name: item, exact: true }).click();
  };

  await pick("Turn On Add-Only");
  await expect(row.getByText("Add-only")).toBeVisible();

  await pick("Turn Off Add-Only");
  await expect(row.getByText("Add-only")).toHaveCount(0);
});
