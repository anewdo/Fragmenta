import { cleanup, Image, keymap, mount, openUrl, signal, Text, View } from "nsh";
import { Button as Press, ResizablePanel, ResizablePanelGroup } from "nsh/base";
import { Window } from "nsh/desktop";
import icon from "./assets/readme/app.png";
import { closeMain, installDesktop, mainOpen } from "./src/desktop";
import { createEditor } from "./src/editor";
import { Editor, NoteList } from "./src/Notebook";
import { Planner } from "./src/Planner";
import { Preferences } from "./src/Preferences";
import { flush, initialize, notify, saveSettings, settings } from "./src/store";
import { Tags } from "./src/Tags";
import { openTile } from "./src/Tiles";
import { Button, Notice, palette } from "./src/ui";

const pages = ["笔记", "待办", "标签", "设置", "关于"] as const;
type Page = typeof pages[number];

function About() {
  return (
    <View class="flex-1 items-center justify-center gap-4" style={{ backgroundColor: palette().panel }}>
      <Image src={icon} class="size-20" />
      <Text class="text-3xl font-bold" style={{ color: palette().ink }}>Fragmenta</Text>
      <Text style={{ color: palette().muted }}>0.1.1   ·   开发者 anewdo</Text>
      <Text style={{ color: palette().muted }}>MIT License © 2026 niuniuzz</Text>
      <View class="flex-row gap-2">
        <Button label="访问项目主页" onPress={() => void openUrl("https://github.com/anewdo/Fragmenta").catch(e => notify(String(e)))} />
        <Button label="查看新版本" onPress={() => void openUrl("https://github.com/anewdo/Fragmenta/releases").catch(e => notify(String(e)))} />
      </View>
    </View>
  );
}

function Main() {
  const page = signal<Page>("笔记");
  const ed = createEditor();
  cleanup(ed.dispose);
  let filter: string | undefined;
  function go(next: Page, tag?: string) {
    if (!ed.flush()) return;
    filter = tag;
    page.set(next);
  }
  keymap.bind("mod+s", () => { if (page() === "笔记" && flush() && ed.note().id) notify("已保存"); });
  keymap.bind("mod+n", () => { if (ed.open()) go("笔记"); });

  return (
    <View class="flex-1" style={{ backgroundColor: palette().bg }}>
      <ResizablePanelGroup class="flex-1" handleStyle={{ backgroundColor: palette().line }}>
        <ResizablePanel fixed size={settings().layout.sidebar_width} minSize={150} maxSize={260}
          onResize={({ size }) => saveSettings({ layout: { ...settings().layout, sidebar_width: size } })}>
          <View class="flex-1 gap-2 px-3 py-5">
            <View class="mb-5 flex-row items-center gap-2 px-1">
              <Image src={icon} class="size-7" />
              <Text class="font-bold" style={{ fontSize: 17, color: palette().ink }}>Fragmenta</Text>
            </View>
            <Each of={pages}>{item => (
              <Press onPress={() => go(item())} accessibilityLabel={item()}
                class="flex-row items-center gap-3 rounded-lg px-4 py-3 hover:opacity-75"
                style={{ backgroundColor: page() === item() ? palette().soft : palette().bg }}>
                <View class="h-4 w-1 rounded-full" style={{ backgroundColor: page() === item() ? palette().accent : palette().line }} />
                <Text style={{ fontSize: 15, fontWeight: page() === item() ? 600 : 400,
                  color: page() === item() ? palette().accent : palette().ink }}>{item()}</Text>
              </Press>
            )}</Each>
            <View class="flex-1" />
            <Button label="新建便笺" primary onPress={openTile} />
            <Text class="text-center text-xs" style={{ color: palette().muted }}>{settings().tile_hotkey.toUpperCase()}</Text>
          </View>
        </ResizablePanel>
        <ResizablePanel minSize={565}>
          <If when={page() === "笔记"}>
            <ResizablePanelGroup class="flex-1" handleStyle={{ backgroundColor: palette().line }}>
              <ResizablePanel fixed minSize={220} maxSize={480} size={settings().layout.notes_list_width}
                onResize={({ size }) => saveSettings({ layout: { ...settings().layout, notes_list_width: size } })}>
                <NoteList ed={ed} filter={filter} />
              </ResizablePanel>
              <ResizablePanel minSize={335}><Editor ed={ed} /></ResizablePanel>
            </ResizablePanelGroup>
          </If>
          <If when={page() === "待办"}><Planner /></If>
          <If when={page() === "标签"}><Tags browse={name => go("笔记", name)} /></If>
          <If when={page() === "设置"}><Preferences /></If>
          <If when={page() === "关于"}><About /></If>
        </ResizablePanel>
      </ResizablePanelGroup>
      <Notice />
    </View>
  );
}

function App() {
  try {
    initialize();
  } catch (error) {
    return (
      <Window id="main" title="Fragmenta" defaultSize={{ width: 520, height: 260 }}>
        {() => (
          <View class="flex-1 gap-3 bg-background p-6">
            <Text class="text-lg font-bold text-foreground">无法打开笔记库</Text>
            <Text class="text-foreground">{String(error)}</Text>
            <Text class="text-muted-foreground">请检查 settings.json、数据目录和写入权限，再重新启动。</Text>
          </View>
        )}
      </Window>
    );
  }
  installDesktop();
  return (
    <Window id="main" title="Fragmenta" open={mainOpen()} closeOnPress={false}
      onClosePress={closeMain} onOpenChange={({ open }) => mainOpen.set(open)}
      restoreBounds defaultPosition={settings().layout.main_window_origin ?? "center"}
      defaultSize={{ width: 1160, height: 740 }} minSize={{ width: 830, height: 540 }}>
      {Main}
    </Window>
  );
}

mount(App);
