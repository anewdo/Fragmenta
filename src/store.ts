import { setColorScheme, signal, type Signal } from "nsh";
import { Fragmenta } from "fragmenta-native";

export interface Settings {
  theme: "Light" | "Dark" | "LiteraryGreen" | "Ceramic" | "Auto";
  editor_font_px: number;
  editor_font_family: string | null;
  editor_line_height: number;
  custom_font_families: string[];
  tile_font_px: number;
  tile_font_family: string | null;
  tile_line_height: number;
  data_dir: string;
  tile_hotkey: string;
  close_to_quit: boolean;
  autostart: boolean;
  layout: {
    sidebar_width: number;
    notes_list_width: number;
    editor_source_width: number;
    tile_width: number;
    tile_height: number;
    main_window_origin: { x: number; y: number } | null;
  };
}

export interface Todo {
  id: number;
  content: string;
  date: string;
  start: string | null;
  end: string | null;
  done: boolean;
}

export interface Note {
  id: number;
  title: string;
  content: string;
  tags: string[];
  created_at: string;
  updated_at: string;
}

export interface Tag {
  id: number;
  name: string;
  color: string | null;
  note_count: number;
}

export function call<T>(route: string, body: unknown = {}): T {
  return JSON.parse(Fragmenta.request(route, JSON.stringify(body)));
}

export let settings: Signal<Settings>;

function applyTheme(mode: Settings["theme"]) {
  setColorScheme(mode === "Auto" ? "system" : mode === "Dark" ? "dark" : "light");
}

export function initialize() {
  const initial = call<Settings>("settings.get");
  settings = signal(initial);
  applyTheme(initial.theme);
}
export const revision = signal(0);
export const message = signal("");
let timer: ReturnType<typeof setTimeout> | undefined;

export function changed() {
  revision.update(n => n + 1);
}

export function notify(text: string) {
  if (timer !== undefined) clearTimeout(timer);
  message.set(text);
  timer = setTimeout(() => message.set(""), 5000);
}

export function saveSettings(patch: Partial<Settings>): boolean {
  try {
    const next = call<Settings>("settings.save", patch);
    if (next.theme !== settings().theme) applyTheme(next.theme);
    settings.set(next);
    return true;
  } catch (error) {
    notify("保存设置失败 · " + String(error));
    return false;
  }
}

// Windows share the same session. Never move the database or quit with pending edits.
export const writers = new Set<() => boolean>();
export function flush(): boolean {
  let ok = true;
  for (const save of writers) if (!save()) ok = false;
  return ok;
}
