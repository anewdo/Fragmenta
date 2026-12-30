import { expect, open, test } from "nsh/test";

const options = { platform: "windows", width: 1180, height: 780 } as const;
const title = "id:note-title";
const body = "id:note-body";

test("switching notes commits the draft, search covers the body and deletion needs confirmation", async () => {
  const app = await open("../App.tsx", options);
  await app.type(title, "湖畔随笔");
  await app.type(body, "# 春天的信号");
  await app.press("新建");
  await app.waitFor("湖畔随笔");
  expect(app.value(title)).toBe("");
  await app.type("id:note-search", "窗外");
  expect(app.shows("湖畔随笔")).toBe(false);
  await app.clear("id:note-search");
  await app.type("id:note-search", "春天");
  await app.press("湖畔随笔");
  expect(app.value(body)).toBe("# 春天的信号");
  await app.press("预览");
  await app.waitFor("春天的信号");
  await app.press("删除");
  await app.press("取消");
  expect(app.value(title)).toBe("湖畔随笔");
  await app.press("删除");
  await app.press("确认删除");
  expect(app.shows("湖畔随笔")).toBe(false);
});

test("a pasted picture is stored as relative Markdown and renders in preview", async () => {
  const app = await open("../App.tsx", options);
  await app.type(title, "样图测试");
  await app.paste(body, { files: [new URL("../assets/readme/app.png", import.meta.url).href] });
  await app.wait(500);
  expect(app.value(body)?.startsWith("![图片](imgs/")).toBe(true);
  await app.press("预览");
  await app.waitFor("id:gallery-image");
  await app.press("删除");
  await app.press("确认删除");
});

test("tags can be attached, renamed, filtered and removed without removing a note", async () => {
  const app = await open("../App.tsx", options);
  await app.press("标签");
  await app.type("id:tag-name", "远足");
  await app.press("新建标签");
  await app.press("笔记");
  await app.type(title, "登山清单");
  await app.press("添加标签");
  await app.press("label:远足");
  await app.press("标签");
  await app.waitFor("1 篇笔记");
  await app.press("编辑");
  await app.clear("id:tag-name");
  await app.type("id:tag-name", "旅行");
  await app.press("保存修改");
  await app.press("label:旅行");
  await app.waitFor("收起筛选");
  expect(app.shows("登山清单")).toBe(true);
  await app.press("标签");
  await app.press("删除");
  await app.press("确认移除");
  await app.press("笔记");
  expect(app.value(title)).toBe("登山清单");
  await app.press("删除");
  await app.press("确认删除");
});

test("editing a note in two windows never lets an older timer overwrite the latest draft", async () => {
  const app = await open("../App.tsx", { ...options, clock: {} });
  await app.type(title, "跨窗口写作");
  await app.type(body, "甲");
  await app.press("保存");
  await app.press("新建便笺");
  await app.press("label:笔记列表");
  await app.press("id:tile-list >> 跨窗口写作");
  await app.waitFor("id:tile-body");
  expect(app.value("id:tile-body")).toBe("甲");
  await app.type(body, "乙");
  expect(app.value("id:tile-body")).toBe("甲乙");
  await app.type("id:tile-body", "丙");
  expect(app.value(body)).toBe("甲乙丙");
  await app.window("tile-1").pressClose();
  await app.clock!.runFor(450);
  await app.press("新建");
  await app.press("跨窗口写作");
  expect(app.value(body)).toBe("甲乙丙");
  await app.press("删除");
  await app.press("确认删除");
});
