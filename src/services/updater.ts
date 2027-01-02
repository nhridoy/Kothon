/**
 * Updater service wrapping `nsh/updater` for both signed `.nshpkg` OTA packages
 * and full desktop binary updates (HTTPS-only, Ed25519 verified, anti-downgrade).
 */

import { openUrl } from "nsh";
import {
  checkForPackage,
  checkForUpdate,
  downloadPackage,
  downloadUpdate,
  installAndRestart,
  restartToPackage,
  runningPackage,
  shellInfo,
} from "nsh/updater";
import { APP_CONFIG } from "../config/app";

export interface UpdateStatus {
  kind: "idle" | "checking" | "up-to-date" | "available" | "downloading" | "ready" | "error";
  label: string;
  progress?: number;
  availableVersion?: string;
  isOta?: boolean;
}

export function getInstalledVersions(): { appVersion: string; packageBuild: number | null } {
  try {
    const shell = shellInfo();
    const pkg = runningPackage();
    return {
      appVersion: shell?.version || APP_CONFIG.APP_VERSION,
      packageBuild: pkg?.build ?? null,
    };
  } catch {
    return { appVersion: APP_CONFIG.APP_VERSION, packageBuild: null };
  }
}

export async function runUpdateCheck(
  onStatus: (status: UpdateStatus) => void
): Promise<void> {
  onStatus({ kind: "checking", label: "Checking for updates…" });
  try {
    // 1. Check signed TSX OTA package first (fast, lightweight, automatic rollback).
    let pkg: Awaited<ReturnType<typeof checkForPackage>> = null;
    try {
      pkg = await checkForPackage();
    } catch {
      // OTA feed may not be configured yet; still try a full app release below.
    }
    if (pkg) {
      onStatus({
        kind: "downloading",
        label: `Downloading update (build ${pkg.build})…`,
        progress: 0,
        isOta: true,
      });
      await downloadPackage();
      onStatus({
        kind: "ready",
        label: `Update ready (build ${pkg.build}). Restarting…`,
        progress: 100,
        isOta: true,
      });
      await restartToPackage();
      return;
    }

    // 2. Fall back to full binary release check.
    let update: Awaited<ReturnType<typeof checkForUpdate>> = null;
    try {
      update = await checkForUpdate();
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      // A missing update manifest (404) means no published update yet; not an error.
      if (/\b404\b/.test(msg)) {
        onStatus({ kind: "up-to-date", label: "You are up to date." });
        return;
      }
      throw err;
    }
    if (!update) {
      onStatus({ kind: "up-to-date", label: "You are up to date." });
      return;
    }

    if (update.canInstall) {
      onStatus({
        kind: "downloading",
        label: `Downloading v${update.version}…`,
        progress: 0,
        availableVersion: update.version,
      });
      await downloadUpdate(({ received, total }) => {
        const pct = total ? Math.round((received / total) * 100) : 0;
        onStatus({
          kind: "downloading",
          label: `Downloading v${update.version} (${pct}%)…`,
          progress: pct,
          availableVersion: update.version,
        });
      });
      onStatus({
        kind: "ready",
        label: `Installing v${update.version}…`,
        progress: 100,
        availableVersion: update.version,
      });
      await installAndRestart();
    } else {
      onStatus({
        kind: "available",
        label: `Version ${update.version} is available.`,
        availableVersion: update.version,
      });
      if (update.url && update.url.startsWith("https://")) {
        await openUrl(update.url);
      }
    }
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    onStatus({ kind: "error", label: msg || "Update check failed." });
  }
}
