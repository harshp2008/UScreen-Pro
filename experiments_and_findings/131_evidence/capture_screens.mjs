// Retakes the desktop app's screenshots (README, docs, site) from the browser mock with sample data: 1280x800 at a
// device scale of 2, dark and light. Run `npm run dev -- --port 1420` in uscreen-pro-gui, then:
//   node capture_screens.mjs <node_modules holding playwright-core> <output folder>
import { createRequire } from "node:module";

const [modules, out] = process.argv.slice(2);
const { chromium } = createRequire(`${modules}/`)("playwright-core");

const browser = await chromium.launch({ executablePath: "/usr/bin/google-chrome", headless: true });

/** A fresh page on the app in the given colour scheme. */
async function app(colorScheme) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, colorScheme });
  await page.goto("http://localhost:1420/");
  await page.getByRole("button", { name: "Settings", exact: true }).waitFor();
  return page;
}

/** Waits for transitions and saves the window as [name].png. */
async function shot(page, name, clip) {
  await page.mouse.move(0, 799);
  await page.waitForTimeout(800);
  await page.screenshot({ path: `${out}/${name}.png`, clip });
  console.log(name);
}

const tab = (page, name) => page.getByRole("tab", { name, exact: true }).click();
const nav = (page, name) => page.locator("nav").getByRole("button", { name }).click();
/* The part right of the sidebar: what the site's crops show. */
const content = (y, height) => ({ x: 240, y, width: 1040, height });

let page = await app("dark");
await tab(page, "Modes");
await shot(page, "dark-settings-modes");
/* The crop starts at the mode selector and ends under the last row. */
const top = (await page.getByText("Touchpad", { exact: true }).first().boundingBox()).y - 12;
const last = await page.getByText("Show stats overlay").boundingBox();
const bottom = (await page.getByText("Seamless pointer handoff").boundingBox()).y;
await shot(page, "set-display", content(top, Math.ceil(Math.max(last.y, bottom) + 40 - top)));
await nav(page, /SM-X616B/);
await shot(page, "dark-device");
await shot(page, "set-device", content(0, 720));
await nav(page, "System health");
await shot(page, "dark-health");
await nav(page, "Advanced");
await shot(page, "dark-advanced");
await nav(page, "Settings");
await page.getByRole("button", { name: "Add device" }).click();
await shot(page, "dark-wizard");
await page.close();

page = await app("light");
await shot(page, "light-settings");
await nav(page, /SM-X616B/);
await shot(page, "light-device");
await browser.close();
