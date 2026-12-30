import { cleanup, keymap, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { currentWindow, displays, Window, windows, type WindowOptions } from "nsh/desktop";
import { showMain } from "./desktop";
import { createEditor } from "./editor";
import { Editor, NoteList } from "./Notebook";
import { tileDraft, Today } from "./Planner";
import { call, notify, saveSettings, settings } from "./store";
import { Notice, palette } from "./ui";

const minimum = { width: 240, height: 280 };
let sequence = 0;

// Use the newest surviving tile's current position, including moves since opening.
function placement(): Pick<WindowOptions, "defaultPosition" | "defaultSize" | "display"> {
  const previous = windows().filter(w => w.id.startsWith("tile-")).pop()?.state();
  const screens = displays();
  let pointer: { x: number; y: number } | null = null;
  if (!previous) {
    try {
      pointer = call("cursor", { displays: screens });
    } catch {
      // Some desktop sessions do not allow reading the cursor location.
    }
  }
  const screen = previous?.display ?? screens.find(({ bounds: { origin, size } }) => pointer &&
    pointer.x >= origin.x && pointer.x < origin.x + size.width &&
    pointer.y >= origin.y && pointer.y < origin.y + size.height
  ) ?? screens.find(d => d.primary) ?? screens[0];
  const layout = settings().layout;
  const width = Math.max(minimum.width, Math.min(layout.tile_width, screen?.visibleBounds.size.width ?? Infinity));
  const height = Math.max(minimum.height, Math.min(layout.tile_height, screen?.visibleBounds.size.height ?? Infinity));
  const defaultSize = { width, height };
  if (!screen) return { defaultSize, defaultPosition: "center" };
  const { origin, size } = screen.visibleBounds;
  const position = (axis: "x" | "y", available: number, extent: number) => {
    const min = origin[axis];
    const max = min + available - extent;
    const start = previous?.bounds.origin[axis];
    if (start !== undefined) return start + 26 > max ? min : Math.max(min, start + 26);
    const center = pointer?.[axis] ?? min + available / 2;
    return Math.max(min, Math.min(center - extent / 2, max));
  };
  const defaultPosition = { x: position("x", size.width, width), y: position("y", size.height, height) };
  return { display: screen.id, defaultSize, defaultPosition };
}

function ResizeEdges() {
  return (
    <>
      <View desktop={{ windowResize: "top" }} class="absolute left-0 right-0 top-0 h-1" />
      <View desktop={{ windowResize: "bottom" }} class="absolute left-0 right-0 bottom-0 h-1" />
      <View desktop={{ windowResize: "left" }} class="absolute left-0 top-0 bottom-0 w-1" />
      <View desktop={{ windowResize: "right" }} class="absolute right-0 top-0 bottom-0 w-1" />
      <View desktop={{ windowResize: "topLeft" }} class="absolute top-0 left-0 size-2.5" />
      <View desktop={{ windowResize: "topRight" }} class="absolute top-0 right-0 size-2.5" />
      <View desktop={{ windowResize: "bottomLeft" }} class="absolute bottom-0 left-0 size-2.5" />
      <View desktop={{ windowResize: "bottomRight" }} class="absolute bottom-0 right-0 size-2.5" />
    </>
  );
}

function Tool(props: { label: string; hint: string; active?: boolean; onPress: () => void }) {
  return (
    <Button
      accessibilityLabel={props.hint}
      selected={props.active}
      onPress={props.onPress}
      class="h-[26px] min-w-[23px] items-center justify-center rounded-md px-1 hover:opacity-70"
      style={{ backgroundColor: props.active ? palette().accent : "transparent" }}
    >
      <Text class="text-xs" style={{ color: props.active ? palette().onAccent : palette().ink }}>{props.label}</Text>
    </Button>
  );
}

function Tile() {
  const win = currentWindow();
  const ed = createEditor();
  cleanup(() => ed.dispose());
  const draft = tileDraft();
  const mode = signal<"editor" | "notes" | "today">("editor");
  const pinned = signal(true);
  const toggle = (target: "notes" | "today") => {
    if (ed.flush()) mode.set(mode() === target ? "editor" : target);
    else mode.set("editor");
  };
  const pin = () => {
    pinned.set(!pinned());
    win.set({ level: pinned() ? "floating" : "normal" });
  };
  const close = () => {
    if (ed.flush()) win.close();
    else mode.set("editor");
  };
  const create = () => { if (ed.open()) mode.set("editor"); };
  keymap.bind("mod+n", create);
  keymap.bind("mod+s", () => { if (mode() === "editor" && ed.flush() && ed.note().id) notify("已保存"); });
  win.on("closePress", close);

  // A move also emits boundsChange. Only actual resizes of this tile should
  // affect the default for the next tile, even if other tiles have resized.
  const initial = settings().layout;
  let lastWidth = initial.tile_width;
  let lastHeight = initial.tile_height;
  win.on("boundsChange", ({ bounds: { size: { width, height } } }) => {
    if (width < minimum.width || height < minimum.height || (width === lastWidth && height === lastHeight)) return;
    if (saveSettings({ layout: { ...settings().layout, tile_width: width, tile_height: height } })) {
      lastWidth = width;
      lastHeight = height;
    }
  });

  return (
    <View class="flex-1 border" style={{ backgroundColor: palette().panel, borderColor: palette().line }}>
      <View class="h-9 flex-row items-center gap-0.5 px-1" style={{ backgroundColor: palette().soft }}>
        <Tool label="＋" hint="新建笔记" onPress={create} />
        <Tool label="笔记" hint="笔记列表" active={mode() === "notes"} onPress={() => toggle("notes")} />
        <Tool label="待办" hint="今日待办" active={mode() === "today"} onPress={() => toggle("today")} />
        <View desktop={{ windowDrag: true }} class="h-full min-w-0 flex-1 items-center justify-center">
          <Text class="text-[11px]" style={{ color: ed.failed() ? palette().danger : palette().muted }}>
            {mode() !== "editor" ? "" : ed.failed() ? "保存失败" : ed.dirty() ? "待保存" : ed.note().id ? "已保存" : "便笺"}
          </Text>
        </View>
        <Tool label="主窗" hint="打开主窗口" onPress={showMain} />
        <Tool label="置顶" hint="切换置顶" active={pinned()} onPress={pin} />
        <Tool label="×" hint="关闭便笺" onPress={close} />
      </View>
      <If when={mode() === "editor"}><Editor ed={ed} compact /></If>
      <If when={mode() === "notes"}><NoteList ed={ed} compact onOpen={() => mode.set("editor")} /></If>
      <If when={mode() === "today"}><Today form={draft} /></If>
      <Notice />
      <ResizeEdges />
    </View>
  );
}

export function openTile() {
  try {
    Window.open(Tile, {
      id: "tile-" + ++sequence,
      title: "Fragmenta · 快捷便笺",
      // Panels inherit the opener as a parent. Tiles must survive the main
      // window being hidden and can drop below it when unpinned.
      kind: "normal",
      frame: "none",
      level: "floating",
      ...placement(),
      minSize: minimum,
      taskbar: false,
      resizable: true,
      minimizable: false,
      maximizable: false,
      activate: true,
      closeOnPress: false,
    }).focus();
  } catch (error) {
    notify(String(error));
  }
}
