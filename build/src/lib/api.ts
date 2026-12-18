// Every call the screens make to the Rust side. Outside the app (a plain
// browser, for previews and tests) the same calls go to sample data instead.

import type { ModelPrice, Settings, Snapshot, UsageRow } from "./types.ts";

export const inApp = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (inApp) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
  }
  const { mockInvoke } = await import("./mock.ts");
  return (await mockInvoke(cmd, args)) as T;
}

export type SettingsPatch = Partial<
  Pick<Settings, "plan_name" | "plan_price_month" | "week_start" | "start_with_computer" | "keep_running_when_closed" | "tray_meter" | "first_run_done">
>;

export const api = {
  state: () => call<Snapshot>("get_state"),
  usage: (fromHour: number, toHour: number) => call<UsageRow[]>("get_usage", { fromHour, toHour }),
  updateSettings: (patch: SettingsPatch) => call<Snapshot>("update_settings", { patch }),
  saveAdminKey: (provider: string, key: string) => call<Snapshot>("save_admin_key", { provider, key }),
  removeAdminKey: (provider: string) => call<Snapshot>("remove_admin_key", { provider }),
  setSyncAddress: (address: string) => call<Snapshot>("set_sync_address", { address }),
  removeSyncAddress: () => call<Snapshot>("remove_sync_address"),
  syncAddress: () => call<string | null>("get_sync_address"),
  runJob: (job: "logs" | "account" | "limits" | "sync" | "everything") => call<void>("run_job", { job }),
  savePrices: (provider: string, models: ModelPrice[]) => call<Snapshot>("save_prices", { provider, models }),
  resetPrices: (provider: string) => call<Snapshot>("reset_prices", { provider }),
  renameMachine: (id: string, name: string) => call<Snapshot>("rename_machine", { id, name }),
  setProviderEnabled: (id: string, enabled: boolean) => call<Snapshot>("set_provider_enabled", { id, enabled }),
  exportCsv: (path: string) => call<number>("export_csv", { path }),
  clearThisComputer: () => call<Snapshot>("clear_this_computer"),
  openUrl: (url: string) => call<void>("open_url", { url }),
};

/** Runs `fn` whenever the Rust side says something changed. */
export async function onChanged(fn: () => void): Promise<() => void> {
  if (inApp) {
    const { listen } = await import("@tauri-apps/api/event");
    return listen("state-changed", fn);
  }
  const { onMockChanged } = await import("./mock.ts");
  return onMockChanged(fn);
}

/** Asks where to save the CSV export. Null when cancelled. */
export async function pickSavePath(defaultName: string): Promise<string | null> {
  if (inApp) {
    const { save } = await import("@tauri-apps/plugin-dialog");
    return save({ defaultPath: defaultName, filters: [{ name: "CSV", extensions: ["csv"] }] });
  }
  return defaultName;
}

export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    const ok = document.execCommand("copy");
    ta.remove();
    return ok;
  }
}

/** A readable message from a failed call. */
export function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return "Something went wrong.";
}
