// Opens the desktop app's pages in headless Chrome against the browser mock and prints which settings each
// one offers. Run `npm run dev -- --port 14200` in uscreen-pro-gui, then:
//   node ui_settings_check.mjs <path to node_modules holding playwright-core> <screenshot folder>
import { createRequire } from "node:module";

const [modules, shots] = process.argv.slice(2);
const { chromium } = createRequire(`${modules}/`)("playwright-core");
const URL_BASE = process.env.UI_URL ?? "http://localhost:14200/";

const browser = await chromium.launch({ executablePath: "/usr/bin/google-chrome", headless: true });

/** Which of the rows in question the current page shows. */
async function rows(page) {
  const main = await page.locator("main").innerText();
  const has = (label) => (main.split("\n").some((line) => line.trim() === label) ? "yes" : "no");
  return `10-bit=${has("10-bit colour depth")} position=${has("Position")} app-locking=${has("App locking")} bitrate=${has("Bitrate ceiling")}`;
}

for (const query of ["", "?encoder=h264_vaapi", "?desktop=other", "?applock=off"]) {
  const page = await browser.newPage({ viewport: { width: 1200, height: 900 } });
  await page.goto(URL_BASE + query);
  await page.getByRole("button", { name: "Settings", exact: true }).waitFor();
  const name = query.replace(/[?=]/g, "_") || "_default";
  console.log(`== ${query || "(defaults: GNOME, hevc_nvenc, app lock on)"}`);

  const sidebar = await page.locator("nav").innerText();
  console.log(`  sidebar has App locking: ${sidebar.includes("App locking") ? "yes" : "no"}`);
  const tabs = await page.getByRole("tablist", { name: "Settings category" }).innerText();
  console.log(`  settings tabs: ${tabs.split("\n").join(", ")}`);

  for (const tab of ["General", "Video", "Modes"]) {
    const button = page.getByRole("tab", { name: tab, exact: true });
    if (!(await button.count())) continue;
    await button.click();
    console.log(`  settings/${tab}: ${await rows(page)}`);
    await page.waitForTimeout(400); // let the tab transition finish before the screenshot
    if (tab !== "General") await page.screenshot({ path: `${shots}/settings_${tab}${name}.png`, fullPage: true });
  }

  await page.locator("nav").getByRole("button", { name: /SM-X616B/ }).click();
  await page.getByRole("button", { name: "Forget Device" }).waitFor();
  console.log(`  device page: ${await rows(page)}`);
  await page.screenshot({ path: `${shots}/device${name}.png`, fullPage: true });
  await page.close();
}

/* The switch itself: off, then on with no applications yet, then add one. */
{
  const page = await browser.newPage({ viewport: { width: 1200, height: 900 } });
  await page.goto(`${URL_BASE}?applock=off`);
  const nav = page.locator("nav");
  const entry = nav.getByRole("button", { name: "App locking" });
  await nav.getByRole("button", { name: "Advanced" }).click();
  console.log(`== app-lock switch\n  off: entry shown=${await entry.count()}`);
  await page.getByRole("switch").first().click();
  console.log(`  switched on, list empty: entry shown=${await entry.count()}`);
  if (await entry.count()) {
    await entry.click();
    await page.screenshot({ path: `${shots}/app_locking.png`, fullPage: true });
    console.log(`  page heading: ${(await page.locator("main h1, main h2").first().innerText()).trim()}`);
  }
  await page.close();
}

await browser.close();
