/**
 * The rows that say when the tablet's screen stays on this computer (record 134): after an unplug (remove, keep for a
 * while, keep), how long, and while the tablet's app is in the background. Used by the global and the device pages.
 */
import { Segmented } from "./ui/controls";
import { SettingRow, SliderRow, SwitchRow, type Override } from "./ui/layout";
import {
  MAX_MINUTES,
  MIN_MINUTES,
  UNPLUG_CHOICES,
  unplugChoice,
  unplugValues,
  type UnplugChoice,
} from "../lib/keepAlive";

/** The three config values the rows edit. */
export interface KeepAliveValues {
  keep_alive: boolean;
  keep_alive_minutes: number;
  keep_display_in_background: boolean;
}

/** Labels of the rows, also used for their "needs Apply" dots and tests. */
export const KEEP_ALIVE_LABELS = {
  unplug: "After the tablet is unplugged",
  minutes: "Keep it for",
  background: "Keep it while the app is in the background",
} as const;

/** The rows; `overrides` (device pages) puts each row under the global-or-device rule. */
export function KeepAliveRows({
  values,
  onChange,
  overrides,
}: {
  values: KeepAliveValues;
  onChange: (patch: Partial<KeepAliveValues>) => void;
  overrides?: { unplug: Override; background: Override };
}) {
  const choice = unplugChoice(values.keep_alive, values.keep_alive_minutes);
  const unplugActive = !overrides || overrides.unplug.enabled;
  return (
    <>
      <SettingRow
        label={KEEP_ALIVE_LABELS.unplug}
        tip="What happens to the tablet's screen on this computer when the tablet is unplugged. Remove: it goes at once and its windows move here. Keep for a while: it stays (at 1 fps) for the time below, then goes. Keep: it stays until the tablet comes back."
        override={overrides?.unplug}
      >
        <Segmented
          label={KEEP_ALIVE_LABELS.unplug}
          value={choice}
          options={UNPLUG_CHOICES}
          onValueChange={(v) => onChange(unplugValues(v as UnplugChoice, values.keep_alive_minutes))}
        />
      </SettingRow>
      {choice === "timed" && unplugActive && (
        <SliderRow
          label={KEEP_ALIVE_LABELS.minutes}
          tip="After this long without the tablet, the screen is removed and its windows move to this computer."
          formatValue={(n) => `${Math.round(n)} min`}
          value={values.keep_alive_minutes}
          min={MIN_MINUTES}
          max={MAX_MINUTES}
          step={1}
          onChange={(keep_alive_minutes) => onChange({ keep_alive_minutes: Math.round(keep_alive_minutes) })}
        />
      )}
      <SwitchRow
        label={KEEP_ALIVE_LABELS.background}
        tip="The tablet is plugged in but the UScreen app is not on its screen (another app, the home screen, the lock screen). Off removes the screen after about two seconds, so its windows move to this computer; they come back when you open the app again."
        checked={values.keep_display_in_background}
        onChange={(keep_display_in_background) => onChange({ keep_display_in_background })}
        override={overrides?.background}
      />
    </>
  );
}
