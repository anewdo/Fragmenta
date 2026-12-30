import { cleanup, keymap, signal } from "nsh";
import { Application, GlobalShortcut, Tray, Window } from "nsh/desktop";
import { flush, notify, saveSettings, settings } from "./store";
import { openTile } from "./Tiles";

// Keep the window mounted when it is hidden so the current selection survives.
export const mainOpen = signal(true);
export const hotkeyBusy = signal(false);
export const hotkeyError = signal("");
let registered = "";

export function showMain() {
  const main = Window.get("main");
  if (main) main.focus();
  else mainOpen.set(true);
}

function requestExit() {
  if (flush()) {
    Application.quit();
  } else {
    Application.cancelQuitRequest();
    showMain();
  }
}

export function closeMain() {
  if (settings().close_to_quit) requestExit();
  else if (flush()) Window.get("main")?.hide();
}

// Accept old settings such as "Control + Alt + KeyN" and "Ctrl+Digit5".
function normalizeKey(raw: string) {
  return raw.toLowerCase().split("+").map(part => part.trim()).join("+")
    .replace(/\bkey([a-z])$/, "$1").replace(/\bdigit([0-9])$/, "$1");
}

function shortcutLabel(key: string) {
  try {
    return keymap.label(key);
  } catch {
    // GlobalShortcut also recognizes PrintScreen, which keymap doesn't.
    return key.toUpperCase();
  }
}

export async function bindHotkey(raw: string, persist = true) {
  if (hotkeyBusy()) return;
  const key = normalizeKey(raw);
  if (!key) {
    notify("请先录制快捷键");
    return;
  }
  // NSH replaces the handler for aliases of the same key. Unregistering
  // the old spelling in that case would remove the new binding as well.
  if (registered && shortcutLabel(registered) === shortcutLabel(key)) return;
  hotkeyBusy.set(true);
  try {
    if (!await GlobalShortcut.register(key, openTile)) {
      GlobalShortcut.unregister(key);
      throw new Error("无法注册 " + shortcutLabel(key) + "，请检查组合键是否被其他程序占用");
    }
    // Retain the old registration until the OS and the settings file both agree.
    if (persist && !saveSettings({ tile_hotkey: key })) {
      GlobalShortcut.unregister(key);
      return;
    }
    if (registered) GlobalShortcut.unregister(registered);
    registered = key;
    hotkeyError.set("");
    if (persist) notify("快捷键已更新");
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error);
    if (!registered) hotkeyError.set(reason);
    notify(reason);
  } finally {
    hotkeyBusy.set(false);
  }
}

export function installDesktop() {
  Application.setQuitMode("explicit");
  Application.setQuitRequestOptions({ system: true });
  mainOpen.set(!Application.launch().args.includes("--silent"));
  // The earlier reopen event has no arguments, including on a silent launch.
  cleanup(Application.on("secondInstance", ({ args }) => {
    if (!args.includes("--silent")) showMain();
  }));
  cleanup(Application.on("quitRequest", requestExit));
  cleanup(Application.on("quit", () => { flush(); }));

  Tray.set({
    tooltip: "Fragmenta",
    onClick: showMain,
    menu: [
      { label: "打开主窗口", onSelect: showMain },
      { label: "新建便笺", onSelect: openTile },
      { type: "separator" },
      { label: "退出", onSelect: requestExit },
    ],
  });
  void bindHotkey(settings().tile_hotkey, false);
  cleanup(() => {
    Tray.set(null);
    GlobalShortcut.unregisterAll();
    registered = "";
  });
}
