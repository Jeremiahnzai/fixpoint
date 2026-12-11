import { cx } from "../../lib/cx";
import { useSettings, type ThemePref } from "../../app/stores/settings";

const OPTIONS: { value: ThemePref; label: string }[] = [
  { value: "system", label: "System" },
  { value: "dark", label: "Dark" },
  { value: "light", label: "Light" },
];

/** Native radio inputs, so arrow keys and screen readers work without extra code. */
export function ThemePicker() {
  const theme = useSettings((s) => s.theme);
  const setTheme = useSettings((s) => s.setTheme);
  return (
    <fieldset className="flex flex-wrap items-center justify-between gap-4 py-2">
      <legend className="float-left text-sm text-text">Theme</legend>
      <div className="flex gap-1 rounded-md border border-border bg-surface-2 p-1">
        {OPTIONS.map((o) => (
          <label key={o.value} className="relative">
            <input
              type="radio"
              name="theme"
              value={o.value}
              checked={theme === o.value}
              onChange={() => setTheme(o.value)}
              className="peer sr-only"
            />
            <span
              className={cx(
                "inline-flex h-7 cursor-pointer items-center rounded-sm px-3 text-sm",
                "peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-accent",
                theme === o.value ? "bg-surface-1 font-medium text-text shadow-1" : "text-text-muted hover:text-text",
              )}
            >
              {o.label}
            </span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}
