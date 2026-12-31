/**
 * Entitlement & payment provider interface.
 * Desktop validates offline Ed25519 license keys via `voice-core`.
 * Mobile store billing (StoreKit 2 / Play Billing) plugs in behind `restorePurchases`.
 */

import { openUrl, platform } from "nsh";
import { APP_CONFIG } from "../config/app";
import { bridge, type Entitlement } from "./bridge";

export const billing = {
  getEntitlement(): Entitlement {
    return bridge.getEntitlement();
  },

  activateLicenseKey(token: string): Entitlement {
    return bridge.activateLicense(token.trim());
  },

  async openCheckout(): Promise<void> {
    if (APP_CONFIG.CHECKOUT_URL.startsWith("https://")) {
      await openUrl(APP_CONFIG.CHECKOUT_URL);
    }
  },

  async restorePurchases(): Promise<Entitlement> {
    if (platform.desktop) {
      return bridge.getEntitlement();
    }
    throw new Error(
      "StoreKit 2 / Google Play Billing restore is configured during Phase 2 mobile packaging (see BLOCKERS.md)."
    );
  },
};
