#!/usr/bin/env node
/**
 * Fetches real TinyASR model pack metadata from HuggingFace API and writes
 * src/data/models.json matching the Section 2A contract schema.
 *
 * Usage: node scripts/sync-models.mjs
 * Zero fabricated hashes, sizes, or URLs. If offline, emits sha256: null
 * and exits with a warning so BLOCKERS.md can record the gap.
 */

import { mkdir, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(__dirname, "..");
const OUTPUT_PATH = resolve(ROOT, "src/data/models.json");

const HF_REPO = "TelegramMessenger/TinyASR";
const API_URL = `https://huggingface.co/api/models/${HF_REPO}/tree/main/models`;
const RESOLVE_BASE = `https://huggingface.co/${HF_REPO}/resolve/main/models`;

// Strict Section 2A allowlists
const ID_RE = /^[a-z0-9_-]{2,16}$/;

function assertValidFilename(filename) {
  if (
    typeof filename !== "string" ||
    filename.length === 0 ||
    filename.includes("/") ||
    filename.includes("\\") ||
    filename.includes("..")
  ) {
    throw new Error(`Invalid model filename: ${filename}`);
  }
}

function assertValidId(id) {
  if (!ID_RE.test(id)) {
    throw new Error(`Invalid model id: ${id}`);
  }
}

/**
 * Curated mapping from language id -> display metadata + pack filename on HuggingFace.
 * Shared multi-language packs point to the exact single .tzf.gz file published upstream.
 */
const LANGUAGE_CATALOG = [
  { id: "en", name: "English", native_name: "English", filename: "en-es-it-pt.tzf.gz" },
  { id: "bn", name: "Bengali", native_name: "বাংলা", filename: "bn.tzf.gz" },
  { id: "es", name: "Spanish", native_name: "Español", filename: "en-es-it-pt.tzf.gz" },
  { id: "fr", name: "French", native_name: "Français", filename: "fr-de.tzf.gz" },
  { id: "de", name: "German", native_name: "Deutsch", filename: "fr-de.tzf.gz" },
  { id: "ar", name: "Arabic", native_name: "العربية", filename: "ar.tzf.gz" },
  { id: "hi", name: "Hindi", native_name: "हिन्दी", filename: "hi-mr-ur.tzf.gz" },
  { id: "ur", name: "Urdu", native_name: "اردو", filename: "hi-mr-ur.tzf.gz" },
  { id: "zh", name: "Chinese", native_name: "中文", filename: "zh.tzf.gz" },
  { id: "ja", name: "Japanese", native_name: "日本語", filename: "ja.tzf.gz" },
  { id: "ko", name: "Korean", native_name: "한국어", filename: "ko.tzf.gz" },
  { id: "it", name: "Italian", native_name: "Italiano", filename: "en-es-it-pt.tzf.gz" },
  { id: "pt", name: "Portuguese", native_name: "Português", filename: "en-es-it-pt.tzf.gz" },
  { id: "ru", name: "Russian", native_name: "Русский", filename: "en-ru-uk.tzf.gz" },
  { id: "uk", name: "Ukrainian", native_name: "Українська", filename: "en-ru-uk.tzf.gz" },
  { id: "mr", name: "Marathi", native_name: "मराठी", filename: "hi-mr-ur.tzf.gz" },
  { id: "tr", name: "Turkish", native_name: "Türkçe", filename: "tr-az.tzf.gz" },
  { id: "id", name: "Indonesian", native_name: "Bahasa Indonesia", filename: "id-ms.tzf.gz" },
  { id: "vi", name: "Vietnamese", native_name: "Tiếng Việt", filename: "vi.tzf.gz" },
  { id: "fa", name: "Persian", native_name: "فارسی", filename: "fa.tzf.gz" },
  { id: "pl", name: "Polish", native_name: "Polski", filename: "pl-cs-sk.tzf.gz" },
  { id: "nl", name: "Dutch", native_name: "Nederlands", filename: "nl-sv-no-da-is-af.tzf.gz" },
  { id: "sv", name: "Swedish", native_name: "Svenska", filename: "nl-sv-no-da-is-af.tzf.gz" },
  { id: "th", name: "Thai", native_name: "ไทย", filename: "th-lo.tzf.gz" },
  { id: "el", name: "Greek", native_name: "Ελληνικά", filename: "el.tzf.gz" },
  { id: "he", name: "Hebrew", native_name: "עברית", filename: "he.tzf.gz" },
  { id: "yue", name: "Cantonese", native_name: "粵語", filename: "yue.tzf.gz" },
  { id: "ta", name: "Tamil", native_name: "தமிழ்", filename: "ta-te-kn-ml.tzf.gz" },
  { id: "te", name: "Telugu", native_name: "తెలుగు", filename: "ta-te-kn-ml.tzf.gz" },
  { id: "hu", name: "Hungarian", native_name: "Magyar", filename: "hu-fi-et.tzf.gz" },
  { id: "ro", name: "Romanian", native_name: "Română", filename: "ro-sq.tzf.gz" },
  { id: "bg", name: "Bulgarian", native_name: "Български", filename: "bg-sr-hr-bs-sl-mk.tzf.gz" },
  { id: "uz", name: "Uzbek", native_name: "Oʻzbek", filename: "uz.tzf.gz" },
  { id: "kk", name: "Kazakh", native_name: "Қазақ", filename: "kk-ky.tzf.gz" },
  { id: "ka", name: "Georgian", native_name: "ქართული", filename: "ka-hy.tzf.gz" },
  { id: "am", name: "Amharic", native_name: "አማርኛ", filename: "am.tzf.gz" },
  { id: "my", name: "Burmese", native_name: "မြန်မာ", filename: "my.tzf.gz" },
  { id: "be", name: "Belarusian", native_name: "Беларуская", filename: "be.tzf.gz" },
  { id: "lt", name: "Lithuanian", native_name: "Lietuvių", filename: "lt-lv.tzf.gz" },
  { id: "ku", name: "Kurdish", native_name: "Kurdî", filename: "ku.tzf.gz" },
  { id: "mn", name: "Mongolian", native_name: "Монгол", filename: "mn.tzf.gz" },
  { id: "tg", name: "Tajik", native_name: "Тоҷикӣ", filename: "tg.tzf.gz" },
  { id: "tk", name: "Turkmen", native_name: "Türkmen", filename: "tk.tzf.gz" },
  { id: "tt", name: "Tatar", native_name: "Татар", filename: "tt-ba.tzf.gz" },
];

const VAD_FILENAME = "silero_vad.onnx.gz";
const LID_FILENAME = "tinylid.bin.gz";

async function fetchRepoFiles() {
  const res = await fetch(API_URL, {
    headers: { Accept: "application/json", "User-Agent": "kotovox-sync-models/1.0" },
  });
  if (!res.ok) {
    throw new Error(`HuggingFace API returned HTTP ${res.status}`);
  }
  const entries = await res.json();
  const map = new Map();
  for (const entry of entries) {
    if (entry.type !== "file" || typeof entry.path !== "string") continue;
    const filename = entry.path.replace(/^models\//, "");
    if (filename.includes("/") || filename.includes("..")) continue;
    const sha256 =
      entry.lfs && typeof entry.lfs.oid === "string" && /^[a-f0-9]{64}$/.test(entry.lfs.oid)
        ? entry.lfs.oid
        : null;
    map.set(filename, {
      filename,
      size_bytes: Number.isFinite(entry.size) ? entry.size : 0,
      sha256,
    });
  }
  return map;
}

async function main() {
  let remote = null;
  try {
    remote = await fetchRepoFiles();
  } catch (err) {
    console.warn(`[sync-models] Network fetch failed: ${err.message}`);
    console.warn("[sync-models] Emitting schema with sha256: null and size_bytes: 0.");
  }

  const models = [];
  for (const lang of LANGUAGE_CATALOG) {
    assertValidId(lang.id);
    assertValidFilename(lang.filename);
    const meta = remote?.get(lang.filename);
    if (remote && !meta) {
      console.warn(`[sync-models] Skipping ${lang.id}: ${lang.filename} not found upstream`);
      continue;
    }
    models.push({
      id: lang.id,
      name: lang.name,
      native_name: lang.native_name,
      filename: lang.filename,
      size_bytes: meta ? meta.size_bytes : 0,
      url: `${RESOLVE_BASE}/${lang.filename}`,
      sha256: meta ? meta.sha256 : null,
    });
  }

  const vadMeta = remote?.get(VAD_FILENAME);
  assertValidFilename(VAD_FILENAME);
  const lidMeta = remote?.get(LID_FILENAME);
  assertValidFilename(LID_FILENAME);
  const catalog = {
    version: 1,
    updated_at: new Date().toISOString(),
    vad: {
      id: "silero_vad",
      filename: VAD_FILENAME,
      size_bytes: vadMeta ? vadMeta.size_bytes : 0,
      url: `${RESOLVE_BASE}/${VAD_FILENAME}`,
      sha256: vadMeta ? vadMeta.sha256 : null,
    },
    lid: {
      id: "tinylid",
      filename: LID_FILENAME,
      size_bytes: lidMeta ? lidMeta.size_bytes : 0,
      url: `${RESOLVE_BASE}/${LID_FILENAME}`,
      sha256: lidMeta ? lidMeta.sha256 : null,
    },
    models,
  };

  await mkdir(dirname(OUTPUT_PATH), { recursive: true });
  await writeFile(OUTPUT_PATH, `${JSON.stringify(catalog, null, 2)}\n`, "utf8");
  const withHash = models.filter((m) => m.sha256 !== null).length;
  console.log(
    `[sync-models] Wrote ${models.length} models (${withHash} with verified SHA-256) to ${OUTPUT_PATH}`
  );
  if (remote && !vadMeta) {
    throw new Error(`Required VAD asset ${VAD_FILENAME} was not found upstream`);
  }
  if (remote && !lidMeta) {
    throw new Error(`Required language detection asset ${LID_FILENAME} was not found upstream`);
  }
}

main().catch((err) => {
  console.error(`[sync-models] Fatal: ${err.message}`);
  process.exitCode = 1;
});
