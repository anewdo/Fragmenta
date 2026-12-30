import { type JSX, Scroll, signal, Text, View } from "nsh";
import { Button as Press, Select, ShortcutInput, Slider, Switch } from "nsh/base";
import { Application, FileDialog } from "nsh/desktop";

import { bindHotkey, hotkeyBusy, hotkeyError } from "./desktop";
import { type Settings, call, changed, flush, notify, saveSettings, settings } from "./store";
import { Button, palette } from "./ui";

const modes = [
  ["Light", "浅色", "#f4f6f9", "#285fbd"],
  ["Dark", "深色", "#222933", "#91baff"],
  ["LiteraryGreen", "文艺绿", "#dbe8db", "#28624e"],
  ["Ceramic", "陶瓷", "#f4e0d2", "#a54b2d"],
  ["Auto", "跟随系统", "#f4f6f9", "#222933"],
] as const;

function Section(props: { title: string; children: JSX.Element }) {
  return (
    <View class="gap-3 rounded-xl border p-4" style={{ backgroundColor: palette().panel, borderColor: palette().line }}>
      <Text class="text-base font-semibold" style={{ color: palette().ink }}>{props.title}</Text>
      {props.children}
    </View>
  );
}

function Appearance() {
  return (
    <Section title="外观">
      <View class="flex-row flex-wrap gap-2">
        {modes.map(([id, label, base, ink]) => (
          <Press
            accessibilityLabel={label}
            selected={settings().theme === id}
            onPress={() => saveSettings({ theme: id })}
            class="h-10 flex-1 min-w-[100px] cursor-pointer flex-row items-center justify-center gap-2 rounded-lg border hover:opacity-80"
            style={{
              backgroundColor: settings().theme === id ? palette().soft : palette().panel,
              borderColor: settings().theme === id ? palette().accent : palette().line,
            }}
          >
            <View class="size-4 overflow-hidden rounded-full border" style={{ backgroundColor: base, borderColor: ink }}>
              <View class="h-2 w-full" style={{ backgroundColor: ink }} />
            </View>
            <Text class="text-sm" style={{ color: settings().theme === id ? palette().accent : palette().ink }}>{label}</Text>
          </Press>
        ))}
      </View>
    </Section>
  );
}

type ScaleKey = "editor_font_px" | "editor_line_height" | "tile_font_px" | "tile_line_height";

function Scale(props: { name: string; field: ScaleKey; value: number; preview: (v: number) => void }) {
  const spacing = props.field.endsWith("_line_height");
  const label = spacing ? "行距" : "字号";
  return (
    <View class="flex-row items-center gap-3">
      <Text class="text-sm" style={{ color: palette().ink }}>{label}</Text>
      <Slider
        accessibilityLabel={props.name + label}
        min={spacing ? 1.2 : 12}
        max={spacing ? 2 : 24}
        step={spacing ? 0.05 : 1}
        value={props.value}
        onChange={({ value }) => props.preview(value as number)}
        onChangeEnd={({ value }) => {
          const v = spacing ? Math.round((value as number) * 20) / 20 : Math.round(value as number);
          saveSettings({ [props.field]: v });
          props.preview(settings()[props.field]);
        }}
        class="flex-1"
        trackClass="h-6 cursor-pointer justify-center px-2"
        indicatorClass="h-1 rounded-full"
        indicatorStyle={{ backgroundColor: palette().line }}
        rangeClass="rounded-full"
        rangeStyle={{ backgroundColor: palette().accent }}
        thumbClass="size-3.5 rounded-full"
        thumbStyle={{ backgroundColor: palette().accent }}
      />
      <Text class="w-14 text-right text-[13px] tabular-nums" style={{ color: palette().muted }}>
        {spacing ? props.value.toFixed(2) + " 倍" : props.value.toFixed(0) + " px"}
      </Text>
    </View>
  );
}

type FontItem = { title: string; value: string };

function Typography(props: { tile: boolean; fonts: FontItem[] }) {
  const name = props.tile ? "便笺" : "编辑器";
  const familyKey = props.tile ? "tile_font_family" : "editor_font_family";
  const sizeKey = props.tile ? "tile_font_px" : "editor_font_px";
  const spacingKey = props.tile ? "tile_line_height" : "editor_line_height";
  const family = () => settings()[familyKey];
  const size = signal(settings()[sizeKey]);
  const spacing = signal(settings()[spacingKey]);
  const setFont = (value: string | null) => {
    const next = value?.trim() || null;
    const fonts = settings().custom_font_families;
    const add = next && !fonts.some(f => f.toLowerCase() === next.toLowerCase());
    saveSettings({ [familyKey]: next, custom_font_families: add ? [...fonts, next] : fonts });
  };
  return (
    <View class="flex-1 min-w-[280px]">
      <Section title={name + "排版"}>
        <Select
          accessibilityLabel={name + "字体"}
          items={props.fonts}
          value={family() ?? ""}
          onChange={({ value }) => setFont(value)}
          searchable
          searchPlaceholder="搜索已安装的字体"
          searchAccessibilityLabel="搜索已安装的字体"
          empty={<Text style={{ color: palette().muted }}>没有匹配的字体</Text>}
          popupClass="max-h-[300px] rounded-lg border p-1.5 shadow-sm"
          popupStyle={{ backgroundColor: palette().panel, borderColor: palette().line }}
          itemClass="rounded-md p-2 text-sm focus:bg-[#7395b52b]"
          itemStyle={{ color: palette().ink }}
          searchClass="h-9 rounded-md px-2 text-sm"
          searchStyle={{ color: palette().ink, backgroundColor: palette().soft }}
          trigger={
            <View class="h-9 w-full cursor-pointer flex-row items-center rounded-lg px-3 hover:opacity-80" style={{ backgroundColor: palette().soft }}>
              <Text class="flex-1 text-sm" style={{ numberOfLines: 1, color: palette().ink }}>{family() || "系统默认"}</Text>
              <Text style={{ color: palette().muted }}>⌄</Text>
            </View>
          }
        />
        <Scale name={name} field={sizeKey} value={size()} preview={size.set} />
        <Scale name={name} field={spacingKey} value={spacing()} preview={spacing.set} />
        <Text
          class="rounded-md px-3 py-2"
          style={{ backgroundColor: palette().bg, color: palette().ink, fontFamily: family() || undefined,
            fontSize: size(), lineHeight: size() * spacing() }}
        >{props.tile ? "快捷便笺  Memo\n记录此刻的灵感。" : "我的笔记  Note\n把想法写下来。"}</Text>
      </Section>
    </View>
  );
}

function Toggle(props: { title: string; checked: boolean; disabled?: boolean; change: (v: boolean) => void }) {
  return (
    <View class="flex-row items-center justify-between">
      <Text class="text-sm" style={{ color: palette().ink }}>{props.title}</Text>
      <Switch
        accessibilityLabel={props.title}
        checked={props.checked}
        disabled={props.disabled}
        onChange={({ checked }) => props.change(checked)}
        class="cursor-pointer disabled:opacity-50"
        trackClass="h-6 w-11 rounded-full p-[3px]"
        trackStyle={{ backgroundColor: props.checked ? palette().accent : palette().muted }}
        thumbClass="size-[18px] rounded-full bg-white transition-transform checked:translate-x-5"
      />
    </View>
  );
}

function SystemSettings() {
  const recording = signal(false);
  const binding = signal(settings().tile_hotkey);
  const loginBusy = signal(true);
  const login = signal(false);
  // Windows can disable the login item independently of settings.json.
  void Application.launchAtLogin().then(login.set)
    .catch(error => notify("读取启动项失败，" + String(error)))
    .finally(() => loginBusy.set(false));

  async function setLogin(enabled: boolean) {
    if (loginBusy()) return;
    const before = login();
    loginBusy.set(true);
    try {
      await Application.setLaunchAtLogin(enabled);
      const actual = await Application.launchAtLogin();
      login.set(actual);
      if (actual !== enabled) {
        notify("请在 Windows 的启动应用设置中确认 Fragmenta 的权限");
      } else if (!saveSettings({ autostart: actual })) {
        await Application.setLaunchAtLogin(before);
        login.set(await Application.launchAtLogin());
      }
    } catch (error) {
      if ((error as { code?: string })?.code === "ERR_FEATURE_UNAVAILABLE_ON_PLATFORM") {
        notify("当前运行环境不支持登录启动，请在安装后的桌面应用中设置");
      } else {
        notify("更新登录启动项失败，" + String(error));
      }
    } finally {
      loginBusy.set(false);
    }
  }

  return (
    <Section title="系统">
      <Toggle title="关闭主窗口时退出应用" checked={settings().close_to_quit}
        change={checked => saveSettings({ close_to_quit: checked })} />
      <Toggle title="登录时启动 Fragmenta" checked={login()} disabled={loginBusy()} change={setLogin} />
      <View class="flex-row flex-wrap items-center gap-3">
        <Text class="flex-1 text-sm" style={{ color: palette().ink }}>新建便笺快捷键</Text>
        <ShortcutInput
          accessibilityLabel="录制新建便笺快捷键"
          placeholder="按下组合键"
          value={binding()}
          onChange={({ value }) => binding.set(value)}
          onFocus={() => recording.set(true)}
          onBlur={() => recording.set(false)}
          class={"h-9 min-w-[156px] cursor-pointer items-center justify-center rounded-lg border px-3 text-sm text-[" + palette().ink + "]"}
          style={{ backgroundColor: palette().soft, borderColor: recording() ? palette().accent : palette().soft }}
        />
        <Button
          label="应用快捷键"
          disabled={hotkeyBusy()}
          onPress={async () => {
            await bindHotkey(binding());
            binding.set(settings().tile_hotkey);
          }}
        />
      </View>
      <Text testID="shortcut-status" class="text-[13px]" style={{ color: hotkeyError() ? palette().danger : palette().muted }}>
        {recording() ? "请按下组合键，按 Esc 结束录制" : hotkeyError() || "当前快捷键为 " + settings().tile_hotkey.toUpperCase()}
      </Text>
    </Section>
  );
}

type ExportReport = { notes: number; assets: number; failures: number; path: string };

function DataSettings() {
  const busy = signal(false);
  async function run(kind: "open" | "move" | "restore" | "export") {
    if (busy()) return;
    busy.set(true);
    try {
      if (kind === "open") {
        call("settings.open");
        return;
      }
      const exporting = kind === "export";
      const path = kind === "restore" ? "" : await FileDialog.openFolder({
        title: exporting ? "选择 Markdown 导出位置" : "选择空文件夹存放数据",
        buttonLabel: exporting ? "导出到这里" : "迁移到这里",
      });
      if (path === null || !flush()) return;
      if (exporting) {
        const report = call<ExportReport>("notes.export", { path });
        const failures = report.failures ? "，" + report.failures + " 项失败" : "";
        notify("已导出 " + report.notes + " 篇笔记、" + report.assets + " 张图片" + failures + "，目录为 " + report.path);
      } else {
        const previous = settings().data_dir;
        const next = call<Settings>("settings.migrate", { path });
        settings.set(next);
        changed();
        notify(next.data_dir === previous ? "已经在使用这个目录" : "已更改存储路径，原目录的副本已保留");
      }
    } catch (error) {
      notify(String(error));
    } finally {
      busy.set(false);
    }
  }
  return (
    <Section title="数据与导出">
      <Text class="text-sm" style={{ color: palette().ink }}>{settings().data_dir}</Text>
      <Text class="text-[13px]" style={{ color: palette().muted }}>
        迁移后，旧数据会留在原目录，新的修改只写入新目录。目标文件夹必须为空，恢复默认位置前请先把原有备份移到别处。
      </Text>
      <View class="flex-row flex-wrap gap-2">
        <Button label="打开当前目录" disabled={busy()} onPress={() => run("open")} />
        <Button label="更改存储路径" disabled={busy()} onPress={() => run("move")} />
        <Button label="恢复默认位置" disabled={busy()} onPress={() => run("restore")} />
        <Button label="导出全部笔记为 Markdown" primary disabled={busy()} onPress={() => run("export")} />
      </View>
    </Section>
  );
}

export function Preferences() {
  let families: string[];
  try {
    families = call<string[]>("settings.fonts");
  } catch (error) {
    families = settings().custom_font_families;
    notify("读取系统字体失败，" + String(error));
  }
  const fonts = [
    { title: "系统默认", value: "" },
    ...families.map(name => ({ title: name, value: name })),
  ];
  return (
    <Scroll class="flex-1">
      <View class="gap-4 p-7">
        <Text class="text-2xl font-bold" style={{ color: palette().ink }}>设置</Text>
        <Appearance />
        <View class="flex-row flex-wrap gap-4">
          <Typography fonts={fonts} tile={false} />
          <Typography fonts={fonts} tile />
        </View>
        <SystemSettings />
        <DataSettings />
      </View>
    </Scroll>
  );
}
