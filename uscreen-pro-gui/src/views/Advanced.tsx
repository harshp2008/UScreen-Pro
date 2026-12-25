/*
 * The Advanced page: the experimental switches (off by default). Presentational; state arrives as props from App.tsx.
 */
import { Check } from "lucide-react";
import { Button } from "@/components/ui/button";
import { PageHeader, Section, SwitchRow } from "../components/ui/layout";

/**
 * Props of the Advanced page: the app-lock switch, whether there are unsaved edits, and the callbacks.
 */
interface Props {
  appLock: boolean;
  dirty: boolean;
  onAppLock: (on: boolean) => void;
  onSave: () => void;
}

/** Settings that change how windows are managed on the host; off by default. */
export function Advanced({ appLock, dirty, onAppLock, onSave }: Props) {
  return (
    <div className="w-full space-y-2">
      <PageHeader title="Advanced">
        <Button size="sm" disabled={!dirty} onClick={onSave}><Check />
          Save
        </Button>
      </PageHeader>

      <Section title="Experimental" hint="Off by default">
        <SwitchRow
          label="Enable App Locking (Mutter)"
          tip="Keep chosen applications on the virtual display; other windows are moved off it. Choose them in App locking, which appears in the sidebar."
          checked={appLock}
          onChange={onAppLock}
        />
      </Section>
    </div>
  );
}
