/**
 * Single source of truth for placeholder app identity tokens and URLs.
 * Renaming the product updates this file, nsh.json, and native extension manifests.
 */

export const APP_CONFIG = {
  APP_NAME: "KotoVox",
  APP_SLUG: "kotovox",
  BUNDLE_ID: "com.example.kotovox",
  APP_GROUP: "group.com.example.kotovox",
  JNI_PKG: "com.example.kotovox.ime",
  UPDATER_BASE_URL: "https://updates.example.com/kotovox",
  MODEL_CDN_BASE_URL: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main",
  APP_VERSION: "0.1.0",
  BUILD_NUMBER: 1,
  DEFAULT_HOTKEY: "mod+shift+space",
  DEFAULT_FREE_MODEL_ID: "en",
  MAX_HISTORY_ITEMS: 10,
  PRO_PRICE_DISPLAY: "$19",
  CHECKOUT_URL: "https://example.com/kotovox/upgrade",
} as const;
