/**
 * Single source of truth for placeholder app identity tokens and URLs.
 * Renaming the product updates this file, nsh.json, and native extension manifests.
 */

export const APP_CONFIG = {
  APP_NAME: "Kothon",
  APP_SLUG: "kothon",
  BUNDLE_ID: "com.binarytech.kothon",
  APP_GROUP: "group.com.binarytech.kothon",
  JNI_PKG: "com.binarytech.kothon.ime",
  UPDATER_BASE_URL: "https://updates.example.com/kothon",
  MODEL_CDN_BASE_URL: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main",
  APP_VERSION: "0.1.2",
  BUILD_NUMBER: 1,
  DEFAULT_HOTKEY: "mod+shift+space",
  DEFAULT_FREE_MODEL_ID: "en",
  MAX_HISTORY_ITEMS: 10,
  PRO_PRICE_DISPLAY: "$19",
  CHECKOUT_URL: "https://example.com/kothon/upgrade",
} as const;
