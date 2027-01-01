import { mount, platform, signal, Text, View, windowSize } from "nsh";
import {
  Button,
  createNavStack,
  NavPage,
  NavStack,
  SplitView,
  Tab,
  Tabs,
  Toggle,
  ToggleGroup,
  type ColumnVisibility,
} from "nsh/base";
import { displays, Window, titleBar, type WindowRef } from "nsh/desktop";
import { Haptics, Icon as TabIcon, TabBar, type TabBarItem } from "nsh/mobile";
import { APP_CONFIG } from "./config/app";
import { VoiceIndicator } from "./components/VoiceIndicator";
import { HomeScreen } from "./screens/HomeScreen";
import { LanguagesScreen } from "./screens/LanguagesScreen";
import { SavedScreen } from "./screens/SavedScreen";
import { SettingsScreen } from "./screens/SettingsScreen";
import { UpgradeScreen } from "./screens/UpgradeScreen";
import { configureBackgroundQuitMode } from "./services/desktop";
import {
  activeTab,
  cancelDictation,
  dictationPhase,
  initStore,
  mainWindowMounted,
  mainWindowOpen,
  panelOpen,
  premiumEnabled,
  toggleDictation,
  type TabId,
} from "./state/store";
import { Icon, iconSvg, type IconName } from "./ui/Icon";
import { glassInteractive, T } from "./ui/tokens";

const TAB_META: ReadonlyArray<{
  id: TabId;
  label: string;
  subtitle: string;
  icon: IconName;
  sfSymbol: string;
}> = [
  { id: "home", label: "Home", subtitle: "Private offline dictation", icon: "home", sfSymbol: "house" },
  { id: "languages", label: "Languages", subtitle: "Offline speech packs", icon: "globe", sfSymbol: "globe" },
  { id: "saved", label: "Saved", subtitle: "Notes kept on this device", icon: "book", sfSymbol: "book" },
  { id: "upgrade", label: "Upgrade", subtitle: "One unlock, every language", icon: "sparkles", sfSymbol: "sparkles" },
  { id: "settings", label: "Settings", subtitle: "Hotkeys, updates, and privacy", icon: "settings", sfSymbol: "gearshape" },
];

function visibleTabs() {
  return premiumEnabled() ? TAB_META : TAB_META.filter((item) => item.id !== "upgrade");
}

function tabMeta(id: TabId) {
  const tabs = visibleTabs();
  return tabs.find((item) => item.id === id) ?? tabs[0] ?? TAB_META[0]!;
}

function renderScreen(id: TabId) {
  if (id === "languages") return <LanguagesScreen />;
  if (id === "saved") return <SavedScreen />;
  if (id === "upgrade") return premiumEnabled() ? <UpgradeScreen /> : <HomeScreen />;
  if (id === "settings") return <SettingsScreen />;
  return <HomeScreen />;
}

/** Escape cancels an active recording while the app has focus. */
function handleEscapeCancel(key: string, repeat: boolean) {
  if (repeat) return;
  if (key.toLowerCase() === "escape" && dictationPhase() === "listening") {
    cancelDictation();
  }
}

const AMBIENT_WASH =
  "radial-gradient(65% 55% at 6% 0%, rgba(37, 99, 235, 0.34), rgba(37, 99, 235, 0) 72%), radial-gradient(60% 55% at 100% 100%, rgba(124, 58, 237, 0.30), rgba(124, 58, 237, 0) 72%), radial-gradient(50% 45% at 96% 4%, rgba(6, 182, 212, 0.22), rgba(6, 182, 212, 0) 70%), radial-gradient(50% 45% at 2% 100%, rgba(236, 72, 153, 0.16), rgba(236, 72, 153, 0) 72%)";

function Brand() {
  return (
    <View class="flex-row items-center gap-2">
      <View class="size-6 items-center justify-center rounded-[7px] bg-accent-light dark:bg-accent-dark">
        <Icon name="mic" size={13} class="text-white" />
      </View>
      <Text class={`text-sm font-semibold tracking-tight ${T.textPrimary}`}>
        {APP_CONFIG.APP_NAME}
      </Text>
    </View>
  );
}

function OfflineLabel() {
  return (
    <View class="flex-row items-center gap-1.5">
      <View class="size-1.5 rounded-full bg-success" />
      <Text class={`text-[11px] ${T.textMuted}`}>Offline</Text>
    </View>
  );
}

function SidebarBody() {
  const tb = titleBar();
  return (
    <View class="flex-1">
      <View
        desktop={{ windowDrag: true }}
        class="flex-row items-center"
        style={{
          height: tb.height || 44,
          paddingLeft: Math.max((tb.left || 0) + 8, 12),
          paddingRight: 12,
        }}
      >
        <Brand />
      </View>

      <View class="flex-1 flex-col px-2.5 pt-3">
        <ToggleGroup axis="vertical" accessibilityLabel="Sections" class="flex-col gap-1">
          <Each of={visibleTabs()} key={(item) => item.id}>
            {(item) => (
              <Toggle
                pressed={activeTab() === item().id}
                accessibilityLabel={item().label}
                onChange={() => activeTab.set(item().id)}
                class={`h-8 flex-row items-center gap-2.5 rounded-[7px] corner-squircle px-2.5 ${T.motionInstant} ${T.focusRing} ${
                  activeTab() === item().id
                    ? "bg-black/8 dark:bg-white/12"
                    : "hover:bg-black/5 dark:hover:bg-white/8"
                }`}
              >
                <Icon
                  name={item().icon}
                  size={15}
                  class={activeTab() === item().id ? T.textAccent : T.textMuted}
                />
                <Text class={`text-sm ${activeTab() === item().id ? "font-medium" : ""} ${T.textPrimary}`}>
                  {item().label}
                </Text>
              </Toggle>
            )}
          </Each>
        </ToggleGroup>
      </View>

      <View class="flex-row items-center gap-2 px-3.5 py-3">
        <View class="size-1.5 rounded-full bg-success" />
        <Text class={`text-[11px] ${T.textMuted}`}>100% offline</Text>
      </View>
    </View>
  );
}

function DetailHeader() {
  const tb = titleBar();
  return (
    <View
      desktop={{ windowDrag: true }}
      class="flex-row items-center justify-between gap-3"
      style={{
        height: tb.height || 44,
        paddingLeft: 20,
        paddingRight: Math.max((tb.right || 0) + 16, 20),
      }}
    >
      <View class="flex-1 min-w-0 flex-row items-baseline gap-2.5">
        <Text class={`text-[15px] font-semibold tracking-tight ${T.textPrimary}`}>
          {tabMeta(activeTab()).label}
        </Text>
        <Text class={`text-xs truncate ${T.textMuted}`}>
          {tabMeta(activeTab()).subtitle}
        </Text>
      </View>
      <View class="flex-row items-center gap-1.5 rounded-full bg-black/5 dark:bg-white/8 px-2 py-0.5">
        <View class="size-1.5 rounded-full bg-success" />
        <Text class={`text-[11px] ${T.textMuted}`}>Offline</Text>
      </View>
    </View>
  );
}

function DesktopShell() {
  const visibility = signal<ColumnVisibility>("all");
  const sidebarNav = createNavStack(["sections"]);
  const detailNav = createNavStack(["main"]);

  return (
    <SplitView
      class="flex-1"
      columnVisibility={visibility()}
      onColumnVisibilityChange={({ columnVisibility }) => visibility.set(columnVisibility)}
      sidebarWidth={{ min: 176, ideal: 208, max: 240 }}
      sidebar={
        <NavStack state={sidebarNav} class="flex-1">
          {() => (
            <NavPage title={APP_CONFIG.APP_NAME} class="flex-1">
              <SidebarBody />
            </NavPage>
          )}
        </NavStack>
      }
      detail={
        <NavStack state={detailNav} class="flex-1">
          {() => (
            <NavPage
              title={APP_CONFIG.APP_NAME}
              header={<DetailHeader />}
              class={`flex-1 ${T.surface}`}
            >
              <View
                class="flex-1 px-5 pt-2 pb-4"
                focusable
                style={{ backgroundImage: AMBIENT_WASH }}
                onKeyDown={(e) => handleEscapeCancel(e.key, e.repeat)}
              >
                {renderScreen(activeTab())}
              </View>
            </NavPage>
          )}
        </NavStack>
      }
    />
  );
}

function CompactShell() {
  const tb = titleBar();
  return (
    <View class={`flex-1 flex-col ${T.surface}`}>
      <View
        desktop={{ windowDrag: true }}
        class="flex-row items-center justify-between"
        style={{
          height: tb.height || 44,
          paddingLeft: Math.max((tb.left || 0) + 8, 16),
          paddingRight: Math.max((tb.right || 0) + 8, 16),
        }}
      >
        <Brand />
        <OfflineLabel />
      </View>

      <View class="px-4 pt-1">
        <Tabs
          orientation="horizontal"
          accessibilityLabel="Sections"
          class="flex-row w-full gap-1 rounded-full bg-black/5 dark:bg-white/8 p-1 corner-round"
          indicatorClass="inset-y-1 rounded-full glass backdrop-blur-xl corner-round"
          indicatorStyle={glassInteractive()}
        >
          <Each of={visibleTabs()} key={(item) => item.id}>
            {(item) => (
              <Tab
                selected={activeTab() === item().id}
                accessibilityLabel={item().label}
                onPress={() => activeTab.set(item().id)}
                class={`group flex-1 items-center justify-center rounded-full py-1.5 ${T.motionInstant} ${T.focusRing}`}
              >
                <Text class="text-xs font-medium text-subtle-light dark:text-subtle-dark group-selected:text-ink-light dark:group-selected:text-ink-dark">
                  {item().label}
                </Text>
              </Tab>
            )}
          </Each>
        </Tabs>
      </View>

      <View
        class="flex-1 px-4 pt-3 pb-4"
        focusable
        style={{ backgroundImage: AMBIENT_WASH }}
        onKeyDown={(e) => handleEscapeCancel(e.key, e.repeat)}
      >
        {renderScreen(activeTab())}
      </View>
    </View>
  );
}

function MobileShell() {
  const nav = createNavStack(["main"]);
  const items = (): TabBarItem[] =>
    visibleTabs().map((item) => ({
      title: item.label,
      icon: <TabIcon symbol={item.sfSymbol} svg={iconSvg(item.icon)} />,
    }));
  const selectedIndex = () => visibleTabs().findIndex((item) => item.id === activeTab());

  return (
    <View class={`relative flex-1 ${T.surface}`}>
      <NavStack state={nav} class="flex-1">
        {() => (
          <NavPage
            title={activeTab() === "home" ? APP_CONFIG.APP_NAME : tabMeta(activeTab()).label}
            class="flex-1"
          >
            <View
              class="flex-1 px-4 pt-3"
              focusable
              style={{ paddingBottom: 80 }}
              onKeyDown={(e) => handleEscapeCancel(e.key, e.repeat)}
            >
              {renderScreen(activeTab())}
            </View>
          </NavPage>
        )}
      </NavStack>
      <TabBar
        items={items()}
        selectedIndex={selectedIndex()}
        onChange={({ index }) => {
          const next = visibleTabs()[index];
          if (!next) return;
          Haptics.selection();
          activeTab.set(next.id);
        }}
        class="absolute left-0 right-0 bottom-0"
      />
    </View>
  );
}

export function App() {
  const nativeMobile = platform.os === "ios" || platform.os === "android";

  if (nativeMobile) return <MobileShell />;
  return windowSize().width < 600 ? <CompactShell /> : <DesktopShell />;
}

const INDICATOR_SIZE = { width: 420, height: 200 };
const INDICATOR_BOTTOM_MARGIN = 28;

/** Bottom-center of the primary display's usable area (above the Dock or taskbar). */
function indicatorOrigin(): { x: number; y: number } {
  const all = displays();
  const display = all.find((item) => item.primary) ?? all[0];
  if (!display) return { x: 0, y: 0 };
  const bounds = display.visibleBounds;
  return {
    x: Math.round(bounds.origin.x + (bounds.size.width - INDICATOR_SIZE.width) / 2),
    y: Math.round(
      bounds.origin.y +
        bounds.size.height -
        INDICATOR_SIZE.height -
        INDICATOR_BOTTOM_MARGIN
    ),
  };
}

function placeIndicator(win: WindowRef): void {
  win.setBounds({ origin: indicatorOrigin(), size: INDICATOR_SIZE });
}

mount(() => {
  void initStore();
  configureBackgroundQuitMode();
  const nativeMobile = platform.os === "ios" || platform.os === "android";
  const origin = indicatorOrigin();
  return (
    <>
      <Window
        id="main"
        title={APP_CONFIG.APP_NAME}
        open={mainWindowMounted()}
        closeOnPress={false}
        onClosePress={() => {
          mainWindowOpen.set(false);
          try {
            Window.get("main")?.hide();
          } catch {
            // Ignore.
          }
        }}
        onOpenChange={({ open }) => {
          if (!open) mainWindowMounted.set(false);
        }}
      >
        <App />
      </Window>
      {nativeMobile ? null : (
        <>
        <Window
          id="voice-indicator"
          title={`${APP_CONFIG.APP_NAME} Voice Input`}
          kind="overlay"
          frame="none"
          transparent
          shadow={false}
          level="floating"
          workspaces="all"
          taskbar={false}
          focusable={false}
          activate={false}
          resizable={false}
          movable={false}
          minimizable={false}
          maximizable={false}
          closable={false}
          closeOnBlur={false}
          closeOnEscape={false}
          pointerEvents="none"
          sizeToContent={false}
          defaultSize={INDICATOR_SIZE}
          defaultPosition={origin}
          open={dictationPhase() === "listening"}
          ref={(win) => placeIndicator(win)}
        >
          <VoiceIndicator />
        </Window>
        <Window
          id="panel"
          title={APP_CONFIG.APP_NAME}
          kind="panel"
          frame="none"
          transparent
          shadow
          level="floating"
          workspaces="all"
          taskbar={false}
          resizable={false}
          movable={false}
          minimizable={false}
          maximizable={false}
          closable={false}
          closeOnBlur={true}
          closeOnEscape={true}
          sizeToContent={false}
          defaultSize={{ width: 280, height: 200 }}
          open={panelOpen()}
          onOpenChange={({ open }) => panelOpen.set(open)}
        >
          <View class="flex-1 flex-col gap-3 p-4">
            <Text class="text-sm font-semibold">{APP_CONFIG.APP_NAME}</Text>
            <Text class="text-xs text-subtle-light dark:text-subtle-dark">
              {dictationPhase() === "listening" ? "Listening…" : "Idle"}
            </Text>
            <Button
              onPress={() => void toggleDictation()}
              class="rounded-md bg-accent-light dark:bg-accent-dark px-3 py-2"
            >
              <Text class="text-xs text-white">
                {dictationPhase() === "listening" ? "Stop Dictation" : "Start Dictation"}
              </Text>
            </Button>
            <Button
              onPress={() => {
                Window.get("main")?.focus();
                panelOpen.set(false);
              }}
              class="rounded-md bg-black/5 dark:bg-white/8 px-3 py-2"
            >
              <Text class="text-xs">Expand to full window</Text>
            </Button>
          </View>
        </Window>
        </>
      )}
    </>
  );
});
