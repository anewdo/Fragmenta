import { expect, open, test } from "nsh/test";

test("hiding the main window leaves the quick note alive to restore it", async () => {
  const app = await open("../App.tsx", { platform: "windows", width: 1180, height: 900 });
  await app.press("设置");
  const toggle = "label:关闭主窗口时退出应用";
  await app.waitFor(toggle);
  const wasEnabled = app.accessibility(toggle)?.checked === "true";
  if (wasEnabled) await app.press(toggle);

  await app.press("新建便笺");
  await app.waitFor("label:打开主窗口");
  await app.window("main").pressClose();
  expect(app.quit()).toBe(false);
  expect(app.window("main").state()?.visible).toBe(false);
  await app.press("label:打开主窗口");
  expect(app.window("main").state()?.visible).toBe(true);
  if (wasEnabled) await app.press(toggle);
  await app.quitRequest();
  expect(app.quit()).toBe(true);
});
