import { open, test } from "nsh/test";

const MOCK_MODELS = [
  {
    id: "en",
    name: "English",
    nativeName: "English",
    filename: "en-es-it-pt.tzf.gz",
    sizeBytes: 32201841,
    url: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/en-es-it-pt.tzf.gz",
    sha256: "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20",
    downloaded: true,
    active: true,
    locked: false,
  },
  {
    id: "bn",
    name: "Bengali",
    nativeName: "বাংলা",
    filename: "bn.tzf.gz",
    sizeBytes: 35834382,
    url: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/bn.tzf.gz",
    sha256: "acf676cdf33b97072f83224a5af7af105f1a4d86d7e448b6a4afc5d387cba791",
    downloaded: false,
    active: false,
    locked: true,
  },
];

const MOCK_VOICE_CORE = {
  "VoiceCore.getPermissions": { microphone: true, accessibility: true },
  "VoiceCore.requestPermissions": { microphone: true, accessibility: true },
  "VoiceCore.listModels": () => MOCK_MODELS,
  "VoiceCore.onDownloadProgress": () => () => {},
  "VoiceCore.getEntitlement": { tier: "free", freeModelId: "en", expiresAt: null },
  "VoiceCore.premiumEnabled": () => true,
  "VoiceCore.listTranscripts": async () => [],
  "VoiceCore.listNotes": async () => [],
  "VoiceCore.previewDictation": async () => "",
  "VoiceCore.startShortcutListener": async () => false,
  "VoiceCore.stopShortcutListener": async () => {},
  "VoiceCore.takeShortcutEvents": () => [],
};

test("renders Kothon home and switches across all desktop tabs", async () => {
  const app = await open("./App.tsx", {
    platform: "macos",
    width: 960,
    height: 700,
    storage: { "dictation.trayOnly": "false", "onboarding.completed": "true" },
    modules: {
      "voice-core": MOCK_VOICE_CORE,
    },
  });

  await app.waitFor("Kothon");
  await app.waitFor("Idle");
  await app.waitFor("Hold to Talk");

  await app.press("Languages");
  await app.waitFor("English");
  await app.waitFor("Bengali");

  await app.press("Saved");
  await app.waitFor("No saved notes");

  await app.press("Upgrade");
  await app.waitFor("One language is free forever. Unlock all offline languages once.");

  await app.press("Settings");
  await app.waitFor("100% offline. Audio never leaves your device.");
  await app.waitFor("Check for Updates");
  await app.waitFor("Smart Cleanup");
  await app.waitFor("Auto Language");
  await app.waitFor("Noise Suppression & Auto Gain");
  await app.waitFor("Quiet Audio (macOS)");
  await app.waitFor("Save Failed Recordings");
  await app.waitFor("MICROPHONE");
  await app.waitFor("VOCABULARY");
  await app.waitFor("Add Word");
  await app.waitFor("DIAGNOSTICS");
  await app.waitFor("No diagnostics yet.");
  app.dispose();
});

test("finishes onboarding and opens the home screen", async () => {
  const app = await open("./App.tsx", {
    platform: "macos",
    width: 960,
    height: 700,
    storage: { "dictation.trayOnly": "false" },
    modules: {
      "voice-core": MOCK_VOICE_CORE,
    },
  });

  await app.waitFor("Welcome to Kothon");
  await app.press("Finish onboarding");
  await app.waitFor("Idle");
  await app.waitFor("Hold to Talk");
  app.dispose();
});
