/*
 * The App locking page: the applications kept on the virtual display. Reached from the sidebar only while app locking
 * is switched on (in Advanced). Presentational; state arrives as props from App.tsx.
 */
import { Check } from "lucide-react";
import { AppLockList } from "../components/ui/AppLockList";
import { Button } from "@/components/ui/button";
import { PageHeader, Section } from "../components/ui/layout";

/**
 * Props of the App locking page: the list, whether there are unsaved edits, and the change and save callbacks.
 */
interface Props {
  apps: string[];
  dirty: boolean;
  onChange: (apps: string[]) => void;
  onSave: () => void;
}

/** The list of application IDs behind the `locked_apps` setting. */
export function AppLocking({ apps, dirty, onChange, onSave }: Props) {
  return (
    <div className="w-full space-y-2">
      <PageHeader title="App locking">
        <Button size="sm" disabled={!dirty} onClick={onSave}><Check />
          Save
        </Button>
      </PageHeader>

      <Section title="Applications">
        <div className="px-3 py-3">
          <p className="mb-2 text-xs text-muted-foreground">
            Application IDs pinned to the virtual display, for example org.gnome.Nautilus or gimp.
          </p>
          <AppLockList apps={apps} onChange={onChange} />
        </div>
      </Section>
    </div>
  );
}
