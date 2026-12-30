import { expect, open, test } from "nsh/test";

const options = { platform: "windows", width: 1180, height: 780 } as const;

test("tiles open independently and remember their own pin state", async () => {
  const app = await open("../App.tsx", options);
  await app.press("新建便笺");
  const pin = "label:切换置顶";
  await app.waitFor(pin);
  expect(app.accessibility(pin)?.selected).toBe(true);
  await app.press(pin);
  expect(app.accessibility(pin)?.selected).toBe(false);
  await app.press("新建便笺");
  expect(app.windowIds()).toEqual(["main", "tile-1", "tile-2"]);
  await app.window("tile-2").pressClose();
  expect(app.windowIds()).toEqual(["main", "tile-1"]);
  expect(app.accessibility(pin)?.selected).toBe(false);
  await app.press("label:关闭便笺");
  expect(app.windowIds()).toEqual(["main"]);
});

test("the system close button saves a new note before its autosave timer fires", async () => {
  const app = await open("../App.tsx", { ...options, clock: {} });
  const title = "临时便笺 " + Date.now();
  await app.press("待办");
  await app.press("新建便笺");
  await app.type("id:tile-title", title);
  await app.type("id:tile-body", "确认关闭时写入");
  expect(app.shows("待保存")).toBe(true);
  await app.window("tile-1").pressClose();
  await app.press("新建便笺");
  await app.press("label:笔记列表");
  await app.press(title);
  await app.waitFor("id:tile-body");
  expect(app.value("id:tile-body")).toBe("确认关闭时写入");
  await app.press("label:删除");
  await app.press("label:确认删除");
  await app.press("label:关闭便笺");
});

test("switching tile views retains the draft, and today's tasks sync to the planner", async () => {
  const app = await open("../App.tsx", { ...options, clock: { time: new Date(2032, 5, 15, 12) } });
  await app.press("新建便笺");
  await app.press("label:今日待办");
  await app.waitFor("今天还没有待办");
  await app.type("id:todo-content", "整理便笺");
  await app.press("label:笔记列表");
  await app.waitFor("id:todo-content", { state: "gone" });
  await app.press("label:今日待办");
  await app.press("label:添加");
  await app.waitFor("整理便笺");
  await app.press("label:标为已完成");
  await app.waitFor("label:标为未完成");
  await app.window("tile-1").pressClose();
  await app.press("待办");
  await app.waitFor("整理便笺");
  expect(app.shows("已完成 1 / 1")).toBe(true);
  await app.press("删除");
  await app.waitFor("这一天没有待办");
});
