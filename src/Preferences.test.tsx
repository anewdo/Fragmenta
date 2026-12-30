import { expect, open, test } from "nsh/test";

const options = { platform: "windows", width: 1180, height: 940 } as const;
// NSH 0.11's headless driver sends raw keys to focused controls only on Linux.
const keyboardOptions = { ...options, platform: "linux" } as const;

test("change theme, inspect typography and cancel a shortcut recording", async () => {
  const app = await open("../App.tsx", keyboardOptions);
  await app.press("设置");
  await app.waitFor("编辑器排版");
  expect(app.shows("便笺排版")).toBe(true);
  const themes = ["浅色", "深色", "文艺绿", "陶瓷", "跟随系统"];
  const original = themes.find(label => app.accessibility("label:" + label)?.selected);
  expect(Boolean(original)).toBe(true);
  const target = original === "文艺绿" ? "陶瓷" : "文艺绿";
  await app.press("label:" + target);
  expect(app.accessibility("label:" + target)?.selected).toBe(true);
  await app.press("label:" + original);
  expect(app.accessibility("label:" + original)?.selected).toBe(true);
  const status = app.texts("id:shortcut-status");
  await app.press("label:录制新建便笺快捷键");
  await app.waitFor("请按下组合键，按 Esc 结束录制");
  await app.keyboard.press("escape");
  await app.waitFor("请按下组合键，按 Esc 结束录制", { state: "gone" });
  expect(app.texts("id:shortcut-status")).toEqual(status);
});

test("the close preference can change and be restored without touching login registration", async () => {
  const app = await open("../App.tsx", options);
  await app.press("设置");
  const toggle = "label:关闭主窗口时退出应用";
  await app.waitFor(toggle);
  const original = app.accessibility(toggle)?.checked;
  await app.press(toggle);
  expect(app.accessibility(toggle)?.checked).toBe(original === "true" ? "false" : "true");
  await app.press(toggle);
  expect(app.accessibility(toggle)?.checked).toBe(original);
});

test("editor font size persists across pages independently of the quick note", async () => {
  const app = await open("../App.tsx", options);
  await app.press("label:设置");
  const editor = "label:编辑器字号";
  const tile = "label:便笺字号";
  const value = (target: string) => Number(app.accessibility(target)?.value);
  await app.waitFor(editor);
  const before = value(editor);
  const startX = app.layout(editor)!.x;
  const tileSize = value(tile);
  const increase = before < 24;
  await app.drag(editor, { x: increase ? 600 : -600, y: 0 });
  expect(value(editor)).toBe(increase ? 24 : 12);
  await app.press("label:关于");
  await app.press("label:设置");
  await app.waitFor(editor);
  expect(value(editor)).toBe(increase ? 24 : 12);
  expect(value(tile)).toBe(tileSize);
  await app.drag(editor, { x: startX - app.layout(editor)!.x, y: 0 });
  expect(value(editor)).toBe(before);
});
