import { expect, test } from "@playwright/test";

// §11: launch → Quick Scan → open finding → export report.
test("launch, Quick Scan, open a finding, export the report", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1, name: "Overview" })).toBeVisible();
  await expect(page.getByRole("navigation", { name: "Main" })).toBeVisible();

  await page.getByRole("navigation", { name: "Main" }).getByRole("link", { name: "Diagnostics" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Diagnostics" })).toBeVisible();
  await page.getByRole("button", { name: /^Quick scan/ }).first().click();

  const finding = page.getByRole("article", { name: "System drive is nearly full" });
  await expect(finding).toBeVisible();
  const evidence = finding.getByRole("button", { name: /^Evidence/ });
  await expect(evidence).toHaveAttribute("aria-expanded", "false");
  await evidence.click();
  await expect(evidence).toHaveAttribute("aria-expanded", "true");
  await expect(finding.getByRole("table")).toBeVisible();

  await page.getByRole("navigation", { name: "Main" }).getByRole("link", { name: "Reports" }).click();
  await page.getByRole("button", { name: /^Export HTML/ }).click();
  await expect(page.getByText(/^Saved to /)).toBeVisible();
});
