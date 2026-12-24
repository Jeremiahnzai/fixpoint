import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

const PAGES = ["Overview", "Diagnostics", "Apps & Screen Time", "Cleanup & Unused Apps", "Drivers & Devices", "Wi-Fi Radar", "Repair Centre", "Reports", "Settings"];

async function open(page: Page, title: string) {
  await page.getByRole("navigation", { name: "Main" }).getByRole("link", { name: title }).click();
  await expect(page.getByRole("heading", { level: 1, name: title })).toBeVisible();
  // Lazy pages: wait until the loading skeletons are gone.
  await expect(page.locator('[aria-busy=true], [role=status][aria-label^="Loading"]')).toHaveCount(0);
}

/** Entrance animations fade content in; axe would measure contrast mid-fade. Looping ones (shimmer) are skipped. */
async function settle(page: Page) {
  await page.waitForFunction(() =>
    document
      .getAnimations()
      .every((a) => a.effect?.getComputedTiming().iterations === Infinity || a.playState !== "running"),
  );
}

async function audit(page: Page, label: string) {
  await settle(page);
  const result = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"]).analyze();
  const summary = result.violations.map((v) => `${v.id} (${v.impact}): ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`);
  expect(summary, `axe violations on ${label}`).toEqual([]);
}

for (const scheme of ["light", "dark"] as const) {
  test(`every page passes axe (WCAG 2.2 AA), ${scheme} theme`, async ({ page }) => {
    // Nine pages and the Wi-Fi details, each audited by axe after its entrance animations settle:
    // well past the 30 s default.
    test.setTimeout(150_000);
    await page.emulateMedia({ colorScheme: scheme });
    await page.goto("/");
    // With a finished scan, Diagnostics and Reports show their full content.
    await open(page, "Diagnostics");
    await page.getByRole("button", { name: /^Quick scan/ }).first().click();
    await expect(page.getByRole("article", { name: "System drive is nearly full" })).toBeVisible();
    for (const title of PAGES) {
      await open(page, title);
      // The process list streams in after the page opens; audit its rows and End task buttons too.
      if (title === "Apps & Screen Time") await expect(page.getByRole("button", { name: /^End task: / }).first()).toBeVisible();
      await audit(page, `${title} (${scheme})`);
      if (title === "Wi-Fi Radar") {
        // The radar (3D or 2D, whichever this browser's graphics get) is one tab stop; Enter opens the
        // access point's details beside it.
        const radar = page.getByRole("group", { name: /radar of nearby Wi-Fi/i });
        const view = (await radar.getAttribute("aria-label"))?.startsWith("3D") ? "3D" : "2D";
        const marker = radar.getByRole("button").and(page.locator('[tabindex="0"]'));
        await marker.focus();
        await page.keyboard.press("Enter");
        await expect(page.getByRole("region", { name: /^Access point details: / })).toBeVisible();
        await audit(page, `Wi-Fi Radar details (${scheme})`);
        await page.keyboard.press("Escape");
        // Low-resource mode: always the 2D radar, whatever the graphics.
        const lowResource = page.getByRole("switch", { name: "Low-resource mode" });
        await lowResource.click();
        await expect(page.getByRole("group", { name: /^Radar of nearby Wi-Fi/ })).toBeVisible();
        await audit(page, `Wi-Fi Radar, Low-resource mode (${scheme})`);
        // Switching it off brings back the view from before: closing the 3D view is not a failure.
        await lowResource.click();
        if (view === "3D") {
          // The 3D group only holds screen-reader buttons (no box of its own): look for its toolbar.
          await expect(page.getByRole("toolbar", { name: "3D view" })).toBeVisible();
          await expect(page.getByText(/the 3D view stopped working/)).toHaveCount(0);
        } else {
          await expect(page.getByRole("group", { name: /^Radar of nearby Wi-Fi/ })).toBeVisible();
        }
        // Traffic: throughput from the live stream, router pings every 2 s.
        await page.getByRole("tab", { name: "Traffic" }).click();
        await expect(page.getByRole("img", { name: /^Throughput over the last 2 minutes\. Now / })).toBeVisible();
        await expect(page.getByRole("img", { name: /^Latency over the last 2 minutes\. Router: average / })).toBeVisible();
        await audit(page, `Wi-Fi Radar, Traffic (${scheme})`);
        // Channels: the spectrum by band with its strip and the advice card, all from the last scan.
        await page.getByRole("tab", { name: "Channels" }).click();
        await expect(page.getByRole("region", { name: "5 GHz channels" })).toBeVisible();
        await expect(page.getByRole("heading", { name: /^Channel 36 is clear here/ })).toBeVisible();
        await audit(page, `Wi-Fi Radar, Channels (${scheme})`);
      }
    }
  });
}

test("keyboard walk-through: skip link, every nav item, visible focus", async ({ page }) => {
  await page.goto("/");
  // The first Tab must land after the app has rendered, or it focuses nothing.
  await expect(page.getByRole("heading", { level: 1, name: "Overview" })).toBeVisible();
  await page.keyboard.press("Tab");
  const skip = page.getByRole("link", { name: "Skip to content" });
  await expect(skip).toBeFocused();
  await page.keyboard.press("Enter");

  for (const title of PAGES) {
    const link = page.getByRole("navigation", { name: "Main" }).getByRole("link", { name: title });
    await link.focus();
    await expect(link).toBeFocused();
    // A visible focus ring (§7): outline or box-shadow must be set on the focused element.
    const ring = await link.evaluate((el) => {
      const s = getComputedStyle(el);
      return (s.outlineStyle !== "none" && s.outlineWidth !== "0px") || s.boxShadow !== "none";
    });
    expect(ring, `${title} link shows no focus ring`).toBe(true);
    await page.keyboard.press("Enter");
    await expect(page.getByRole("heading", { level: 1, name: title })).toBeVisible();
    await expect(link).toHaveAttribute("aria-current", "page");
  }

  // Tab order reaches the page content and never gets stuck (no keyboard trap).
  const seen = new Set<string>();
  for (let i = 0; i < 40; i++) {
    await page.keyboard.press("Tab");
    const id = await page.evaluate(() => {
      const el = document.activeElement;
      return el ? `${el.tagName}:${el.textContent?.trim().slice(0, 40) ?? ""}:${el.getAttribute("aria-label") ?? ""}` : "none";
    });
    seen.add(id);
  }
  expect(seen.size).toBeGreaterThan(5);
});
