import { cleanup, computed, Scroll, signal, Text, View } from "nsh";
import { Button, Calendar, type CalendarEntry, Dialog, Input, TimeField } from "nsh/base";
import { call, changed, notify, revision, settings, type Todo } from "./store";
import { Button as Action, palette } from "./ui";

// Task dates are local civil dates. UTC conversion can move midnight to yesterday.
function iso(date: Date) {
  const pad = (value: number) => String(value).padStart(2, "0");
  return [date.getFullYear(), pad(date.getMonth() + 1), pad(date.getDate())].join("-");
}

const today = () => iso(new Date());

function itemLabel({ kind, value }: CalendarEntry) {
  switch (kind) {
    case "previous": return "‹";
    case "next": return "›";
    case "monthToggle":
    case "month": return value + "月";
    case "yearToggle": return value + "年";
    case "weekday": return "日一二三四五六"[value];
    default: return String(value);
  }
}

function timeRange() {
  const timed = signal(false);
  const start = signal("09:00");
  const end = signal("10:00");
  function reset(from?: string | null, to?: string | null) {
    timed.set(Boolean(from && to));
    start.set(from || "09:00");
    end.set(to || "10:00");
  }
  function validate() {
    if (timed() && end() <= start()) {
      throw new Error("结束时间须晚于开始时间，跨天请拆成两条待办");
    }
  }
  return { timed, start, end, reset, validate };
}

function TimeInputs(props: { range: ReturnType<typeof timeRange>; compact?: boolean }) {
  const r = props.range;
  function Clock(props: { field: typeof r.start; label: string }) {
    return (
      <TimeField
        accessibilityLabel={props.label}
        hourCycle="h23"
        value={props.field()}
        onChange={({ value }) => props.field.set(value)}
        class="h-9 w-[84px] flex-row items-center justify-center rounded-lg border"
        style={{ backgroundColor: palette().soft, borderColor: palette().line }}
        segmentClass="rounded px-1 focus:bg-[#80808050]"
        segmentStyle={{ color: palette().ink }}
        separatorStyle={{ color: palette().muted }}
      />
    );
  }
  return (
    <View class={props.compact ? "gap-2" : "flex-row items-center gap-3"}>
      <Button
        accessibilityLabel="指定时间"
        selected={r.timed()}
        onPress={() => r.timed.set(!r.timed())}
        class="flex-row items-center gap-2 self-start"
        style={{ height: props.compact ? 24 : 36 }}
      >
        <View class="size-4 items-center justify-center rounded border"
          style={{ backgroundColor: r.timed() ? palette().accent : palette().panel, borderColor: r.timed() ? palette().accent : palette().muted }}>
          <Text class="text-xs" style={{ color: palette().onAccent }}>{r.timed() ? "✓" : ""}</Text>
        </View>
        <Text class="text-sm" style={{ color: palette().ink }}>指定时间</Text>
      </Button>
      <If when={r.timed()}>
        <View class="flex-row items-center gap-2">
          <Clock field={r.start} label="开始时间" />
          <Text style={{ color: palette().muted }}>至</Text>
          <Clock field={r.end} label="结束时间" />
        </View>
      </If>
    </View>
  );
}

function draft() {
  const content = signal("");
  const range = timeRange();
  const reset = (todo?: Todo) => {
    content.set(todo?.content ?? "");
    range.reset(todo?.start, todo?.end);
  };
  const save = (date: string, original?: Todo) => {
    const text = content().trim();
    if (!text) throw new Error("请填写待办内容");
    range.validate();
    const todo: Todo = {
      id: original?.id ?? 0, date, content: text, done: original?.done ?? false,
      start: range.timed() ? range.start() : null,
      end: range.timed() ? range.end() : null,
    };
    call("saveTodo", todo);
    changed();
  };
  return { content, range, save, reset };
}

function ContentInput(props: { form: ReturnType<typeof draft>; submit: () => void }) {
  return (
    <Input
      autoFocus
      testID="todo-content"
      placeholder="待办内容"
      value={props.form.content()}
      onChange={({ value }) => props.form.content.set(value)}
      onSubmit={props.submit}
      class="min-w-0 flex-1 h-9 rounded-lg border px-3 text-sm"
      style={{
        backgroundColor: palette().panel, borderColor: palette().line, color: palette().ink,
        placeholderColor: palette().muted, caretColor: palette().accent,
      }}
    />
  );
}

function listFor(date: () => string) {
  return computed(() => {
    revision();
    try {
      return { rows: call<Todo[]>("todos", { from: date(), to: date() }), error: "" };
    } catch (error) {
      return { rows: [] as Todo[], error: String(error) };
    }
  });
}

function TodoList(props: { list: ReturnType<typeof listFor>; edit?: (item: Todo) => void }) {
  const modify = (item: Todo, remove: boolean) => {
    try {
      if (remove) call("deleteTodo", { id: item.id });
      else call("saveTodo", { ...item, done: !item.done });
      changed();
    } catch (error) {
      notify(String(error));
    }
  };
  return (
    <View>
      <If when={props.list().error}>
        <View class="gap-2">
          <Text style={{ color: palette().danger }}>{props.list().error}</Text>
          <Action label="重试" onPress={changed} />
        </View>
      </If>
      <If when={!props.list().error && !props.list().rows.length}>
        <Text class="py-6 text-center text-sm" style={{ color: palette().muted }}>
          {props.edit ? "这一天没有待办" : "今天还没有待办"}
        </Text>
      </If>
      <Each of={props.list().rows} key={item => item.id}>
        {item => (
          <View class="flex-row items-center gap-3 border-b py-3" style={{ borderColor: palette().line }}>
            <Button
              accessibilityLabel={item().done ? "标为未完成" : "标为已完成"}
              onPress={() => modify(item(), false)}
              class="size-[23px] items-center justify-center rounded-full border"
              style={{ borderColor: item().done ? palette().accent : palette().muted, backgroundColor: item().done ? palette().accent : palette().panel }}
            >
              <Text style={{ color: palette().onAccent }}>{item().done ? "✓" : ""}</Text>
            </Button>
            <View class="min-w-0 flex-1 gap-1">
              <Text style={{
                color: item().done ? palette().muted : palette().ink,
                textDecorationLine: item().done ? "line-through" : "none",
                fontSize: props.edit ? settings().editor_font_px : settings().tile_font_px,
              }}>{item().content}</Text>
              <Text class="text-xs" style={{ color: palette().muted, textDecorationLine: item().done ? "line-through" : "none" }}>
                {item().start && item().end ? item().start + " – " + item().end : "全天"}
              </Text>
            </View>
            <If when={!!props.edit}>
              <Action label="编辑" onPress={() => props.edit?.(item())} />
            </If>
            <Button class="px-1 py-2 hover:opacity-70" onPress={() => modify(item(), true)}>
              <Text class="text-sm" style={{ color: palette().danger }}>删除</Text>
            </Button>
          </View>
        )}
      </Each>
    </View>
  );
}

// The calendar renders each date separately. Keep one query per displayed month
// and revision, including spillover days at both ends of the grid.
function monthMarkers() {
  let previous = "";
  const marks = new Map<string, boolean>();
  return (item: CalendarEntry) => {
    if (!item.date) return undefined;
    const key = [item.year, item.month, revision()].join("/");
    if (previous !== key) {
      previous = key;
      marks.clear();
      const from = iso(new Date(item.year, item.month - 1, -6));
      const to = iso(new Date(item.year, item.month, 7));
      try {
        for (const task of call<Todo[]>("todos", { from, to })) {
          marks.set(task.date, task.done && marks.get(task.date) !== false);
        }
      } catch {
        // The selected day's list reports database failures and offers retry.
      }
    }
    return marks.get(item.date);
  };
}

function Month(props: { selected: string; select: (date: string) => void }) {
  const mark = monthMarkers();
  return (
    <Calendar
      class="w-full"
      firstDayOfWeek={1}
      value={props.selected}
      onChange={({ value }) => { if (typeof value === "string") props.select(value); }}
      previousAccessibilityLabel="上个月"
      nextAccessibilityLabel="下个月"
      headerClass="mb-2"
      itemClass="h-9 items-center justify-center rounded-lg hover:bg-[#80808020] focus-visible:border"
      renderItem={item => (
        <View class="h-8 min-w-8 items-center justify-center rounded-lg px-1"
          style={{ backgroundColor: item.date === props.selected ? palette().accent : "transparent" }}>
          <Text style={{
            fontSize: item.kind === "previous" || item.kind === "next" ? 22 : 14,
            fontWeight: item.today ? "700" : "400",
            color: item.date === props.selected ? palette().onAccent : item.today ? palette().accent
              : item.outside || item.kind === "weekday" ? palette().muted : palette().ink,
          }}>{itemLabel(item)}</Text>
          <If when={mark(item) !== undefined}>
            <View class="absolute bottom-0.5 size-1 rounded-full"
              style={{ backgroundColor: item.date === props.selected ? palette().onAccent : mark(item) ? palette().muted : palette().accent }} />
          </If>
        </View>
      )}
    />
  );
}

export function Planner() {
  const selected = signal(today());
  const reset = signal(0);
  const compact = signal(false);
  const list = listFor(selected);
  const current = signal<Todo | undefined>(undefined);
  const form = draft();
  const visible = signal(false);
  const error = signal("");
  const edit = (item?: Todo) => {
    current.set(item);
    form.reset(item);
    error.set("");
    visible.set(true);
  };
  const save = () => {
    try {
      // A tile can complete the task while this dialog is open.
      const editing = current();
      const latest = editing && list().rows.find(row => row.id === editing.id);
      if (editing && !latest) throw new Error(list().error || "此待办已被删除");
      form.save(latest?.date ?? selected(), latest);
      visible.set(false);
    } catch (e) {
      error.set(e instanceof Error ? e.message : String(e));
    }
  };
  const progress = computed(() => {
    const rows = list().rows;
    return rows.length ? "已完成 " + rows.filter(row => row.done).length + " / " + rows.length : "";
  });
  const dateLabel = () => selected().replace("-", "年").replace("-", "月") + "日";
  const card = () => ({ backgroundColor: palette().panel, borderColor: palette().line, borderWidth: 1, borderRadius: 14 });
  return (
    <View class="flex-1 gap-5" onLayout={({bounds}) => compact.set(bounds.size.width < 740)}
      style={{ padding: compact() ? 14 : 28 }}>
      <View class="flex-row items-center gap-2">
        <Text class="flex-1 text-[23px] font-bold" style={{ color: palette().ink }}>待办</Text>
        <Action label="今天" onPress={() => { selected.set(today()); reset.update(n => n + 1); }} />
        <Action label="新建待办" primary onPress={() => edit()} />
      </View>
      <View class="min-h-0 flex-1 flex-row" style={{ gap: compact() ? 10 : 20 }}>
        <Scroll class="flex-none" style={{ width: compact() ? 258 : 310 }}>
          <View class="gap-4" style={{ ...card(), padding: compact() ? 12 : 16 }}>
            <Each of={[reset()]} key={id => id}>
              {() => <Month selected={selected()} select={value => selected.set(value)} />}
            </Each>
            <View class="flex-row justify-center gap-4">
              <Text class="text-xs" style={{ color: palette().accent }}>●  未完成</Text>
              <Text class="text-xs" style={{ color: palette().muted }}>●  全部完成</Text>
            </View>
          </View>
        </Scroll>
        <View class="min-w-0 flex-1 gap-3" style={{ ...card(), padding: compact() ? 12 : 20 }}>
          <View class="flex-row flex-wrap items-center justify-between">
            <Text class="text-lg font-semibold" style={{ color: palette().ink }}>{dateLabel()}</Text>
            <Text class="text-sm" style={{ color: palette().muted }}>{progress()}</Text>
          </View>
          <Scroll class="flex-1"><TodoList list={list} edit={edit} /></Scroll>
        </View>
      </View>
      <Dialog open={visible()} onOpenChange={({ open }) => visible.set(open)} accessibilityLabel={current() ? "编辑待办" : "新建待办"}
        backdropStyle={{ backgroundColor: "#00000048" }} style={{ flex: 1, alignItems: "center", justifyContent: "center" }}>
        <View class="w-[420px] gap-4 p-5" style={card()}>
          <View class="flex-row items-center justify-between">
            <Text class="text-lg font-semibold" style={{ color: palette().ink }}>{current() ? "编辑待办" : "新建待办"}</Text>
            <Text style={{ color: palette().muted }}>{selected()}</Text>
          </View>
          <View class="flex-row"><ContentInput form={form} submit={save} /></View>
          <TimeInputs range={form.range} />
          <If when={!!error()}><Text style={{ color: palette().danger }}>{error()}</Text></If>
          <View class="flex-row justify-end gap-2">
            <Action label="取消" onPress={() => visible.set(false)} />
            <Action label="保存" primary onPress={save} />
          </View>
        </View>
      </Dialog>
    </View>
  );
}

// Preserve unfinished input even while the tile shows its editor or note list.
export function tileDraft() {
  return { ...draft(), expanded: signal(true) };
}

export function Today(props: { form: ReturnType<typeof tileDraft> }) {
  const day = signal(today());
  const timer = setInterval(() => day.set(today()), 30000);
  cleanup(() => clearInterval(timer));
  const list = listFor(day);
  const form = props.form;
  const add = () => {
    try {
      day.set(today());
      form.save(day());
      form.reset();
    } catch (e) {
      notify(e instanceof Error ? e.message : String(e));
    }
  };
  return (
    <Scroll class="flex-1">
      <View class="gap-2 p-3">
        <Button class="self-start" accessibilityLabel="展开或收起新增待办" onPress={() => form.expanded.set(!form.expanded())}>
          <Text class="text-sm" style={{ color: palette().ink }}>{form.expanded() ? "⌄ 新增待办" : "› 新增待办"}</Text>
        </Button>
        <If when={form.expanded()}>
          <View class="flex-row items-center gap-2">
            <ContentInput form={form} submit={add} />
            <Action label="添加" primary onPress={add} />
          </View>
          <TimeInputs range={form.range} compact />
        </If>
        <TodoList list={list} />
      </View>
    </Scroll>
  );
}
