// Test-only extension (record 134): moves each new normal window to the last monitor once, maximizes the one titled
// "B", and writes monitors and windows to $WINTEST_OUT five times a second.
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

export default class WinTest extends Extension {
    enable() {
        this._out = GLib.getenv('WINTEST_OUT');
        this._moved = new Set();
        this._timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 200, () => {
            try {
                this._tick();
            } catch (e) {
                logError(e, 'wintest');
            }
            return GLib.SOURCE_CONTINUE;
        });
    }

    _tick() {
        const d = global.display;
        const n = d.get_n_monitors();
        const monitors = [];
        for (let i = 0; i < n; i++) {
            const g = d.get_monitor_geometry(i);
            monitors.push({i, x: g.x, y: g.y, w: g.width, h: g.height});
        }
        const windows = global.get_window_actors()
            .map(a => a.meta_window)
            .filter(w => [Meta.WindowType.NORMAL, Meta.WindowType.DIALOG, Meta.WindowType.MODAL_DIALOG].includes(w.get_window_type()))
            .map(w => {
                // Only until the first monitor change: move to the last monitor (retried, since the first placement
                // can land after an early move), then maximize B once it is there.
                if (!this._done && n > 1 && w.get_title()) {
                    if (w.get_monitor() !== n - 1)
                        w.move_to_monitor(n - 1);
                    else if (w.get_title() === 'B' && !w.get_maximized())
                        w.maximize(Meta.MaximizeFlags.BOTH);
                }
                if (n === 1)
                    this._done = true;
                const r = w.get_frame_rect();
                return {
                    title: w.get_title(), type: w.get_window_type(), monitor: w.get_monitor(), x: r.x, y: r.y, w: r.width, h: r.height,
                    maximized: w.get_maximized(), minimized: w.minimized,
                };
            });
        GLib.file_set_contents(this._out, JSON.stringify({monitors, primary: d.get_primary_monitor(), windows}));
    }

    disable() {
        GLib.source_remove(this._timer);
    }
}
