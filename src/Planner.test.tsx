import { expect, open, test } from "nsh/test";

const options = { platform: "windows", width: 1180, height: 780 } as const;

test("select a leap day, add and edit its timed task, and check off the result", async () => {
  const app = await open("../App.tsx", { ...options, clock: { time: new Date(2032, 0, 15, 12) } });
  await app.press("待办");
  await app.press("label:下个月");
  await app.press("label:2032-02-29");
  await app.waitFor("2032年02月29日");
  await app.waitFor("这一天没有待办");
  await app.press("新建待办");
  await app.press("label:保存");
  await app.waitFor("请填写待办内容");
  await app.type("id:todo-content", "核对库存");
  await app.press("label:指定时间");
  await app.press("label:保存");
  await app.waitFor("09:00 – 10:00");
  await app.waitFor("核对库存");
  await app.press("今天");
  await app.waitFor("2032年01月15日");
  expect(app.shows("核对库存")).toBe(false);
  await app.press("label:下个月");
  await app.press("label:2032-02-29");
  await app.press("label:标为已完成");
  await app.waitFor("已完成 1 / 1");
  await app.press("label:编辑");
  await app.clear("id:todo-content");
  await app.type("id:todo-content", "归档库存记录");
  await app.press("label:指定时间");
  await app.press("label:保存");
  await app.waitFor("归档库存记录");
  expect(app.shows("全天")).toBe(true);
  await app.press("label:标为未完成");
  await app.waitFor("已完成 0 / 1");
  await app.press("删除");
  await app.waitFor("这一天没有待办");
});

test("reject an inverted time range and allow cancellation", async () => {
  const app = await open("../App.tsx", options);
  await app.press("待办");
  await app.press("新建待办");
  await app.type("id:todo-content", "无效时间测试");
  await app.press("label:指定时间");
  await app.type("label:开始时间", "11");
  await app.press("label:保存");
  await app.waitFor("结束时间须晚于开始时间，跨天请拆成两条待办");
  await app.press("label:取消");
  await app.waitFor("id:todo-content", { state: "gone" });
  expect(app.shows("无效时间测试")).toBe(false);
});
