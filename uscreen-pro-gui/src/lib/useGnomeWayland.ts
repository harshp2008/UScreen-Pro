/*
 * useGnomeWayland.ts: whether this session is GNOME on Wayland, which decides the rows that only mean something there
 * or nowhere there.
 */
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

/** `true` on GNOME Wayland, `false` elsewhere, `null` until the backend has answered. */
export function useGnomeWayland(): boolean | null {
  const [gnome, setGnome] = useState<boolean | null>(null);
  useEffect(() => {
    /* The command that gates the Dynamic pen style answers exactly this question. */
    invoke<boolean>("dynamic_pen_available").then(setGnome).catch(() => setGnome(false));
  }, []);
  return gnome;
}
