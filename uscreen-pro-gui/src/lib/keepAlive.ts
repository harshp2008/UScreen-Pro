/**
 * The keep-alive settings (record 134) as the settings pages show them. config.toml has three keys: `keep_alive`
 * (hold the tablet's screen after an unplug), `keep_alive_minutes` (how long, 0 = until the tablet comes back) and
 * `keep_display_in_background` (keep it while the tablet's app is not on screen). The pages show the first two as
 * one three-way choice.
 */
import type { Option } from "./options";

/** What happens to the tablet's screen after an unplug. */
export type UnplugChoice = "remove" | "timed" | "forever";

/** The three-way choice for "After the tablet is unplugged". */
export const UNPLUG_CHOICES: Option[] = [
  { value: "remove", label: "Remove" },
  { value: "timed", label: "Keep for a while" },
  { value: "forever", label: "Keep" },
];

/** Minutes offered when "Keep for a while" is picked and no time was set yet. */
export const DEFAULT_MINUTES = 10;

/** The slider's range, in minutes. */
export const MIN_MINUTES = 1;
export const MAX_MINUTES = 120;

/** The choice that `keep_alive` and `keep_alive_minutes` stand for. */
export function unplugChoice(keepAlive: boolean, minutes: number): UnplugChoice {
  if (!keepAlive) return "remove";
  return minutes > 0 ? "timed" : "forever";
}

/** The config values for a choice; `minutes` is the current value, kept when it already means "timed". */
export function unplugValues(choice: UnplugChoice, minutes: number): { keep_alive: boolean; keep_alive_minutes: number } {
  switch (choice) {
    case "remove":
      return { keep_alive: false, keep_alive_minutes: minutes };
    case "forever":
      return { keep_alive: true, keep_alive_minutes: 0 };
    case "timed":
      return { keep_alive: true, keep_alive_minutes: minutes > 0 ? minutes : DEFAULT_MINUTES };
  }
}

/** A short label for a choice, as shown for an inherited (global) value. */
export function unplugLabel(keepAlive: boolean, minutes: number): string {
  switch (unplugChoice(keepAlive, minutes)) {
    case "remove":
      return "Remove";
    case "forever":
      return "Keep";
    case "timed":
      return `Keep ${minutes} min`;
  }
}
