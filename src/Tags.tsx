import { computed, Scroll, signal, Text, View } from "nsh";
import { Button as Press } from "nsh/base";
import { call, changed, flush, notify, revision, type Tag } from "./store";
import { renameInEditors } from "./editor";
import { Button, Field, palette } from "./ui";

export function useTags() {
  return computed(() => {
    revision();
    try {
      return call<Tag[]>("tags");
    } catch (error) {
      notify(String(error));
      return [];
    }
  });
}

export function TagChip(props: { tag: Tag; selected: boolean; press: () => void }) {
  return (
    <Press class="flex-row items-center gap-1.5 rounded-md px-2 py-1.5 hover:opacity-70"
      style={{ backgroundColor: props.selected ? palette().soft : palette().bg }}
      accessibilityLabel={props.tag.name} onPress={props.press}>
      <View class="size-2 rounded-full" style={{ backgroundColor: props.tag.color ?? palette().muted }} />
      <Text style={{ fontSize: 13, color: props.selected ? palette().accent : palette().ink }}>
        {(props.selected ? "✓ " : "") + props.tag.name}
      </Text>
    </Press>
  );
}

const colors = [null, "#3274c9", "#16846d", "#c78729", "#cd4e58", "#9960bd", "#687c8c"];

export function Tags(props: { browse: (tag: string) => void }) {
  const tags = useTags();
  const editing = signal<Tag | null>(null);
  const name = signal("");
  const color = signal<string | null>(null);
  const deleting = signal<Tag | null>(null);

  function choose(tag: Tag | null) {
    editing.set(tag);
    name.set(tag?.name ?? "");
    color.set(tag?.color ?? null);
    deleting.set(null);
  }

  function submit() {
    const to = name().trim();
    if (!to) return notify("请输入标签名");
    if (!flush()) return;
    try {
      const old = editing();
      if (!old) {
        call("createTag", { name: to, color: color() });
      } else {
        if (old.name !== to) {
          call("renameTag", { name: old.name, to });
          renameInEditors(old.name, to);
          editing.set({ ...old, name: to });
        }
        if (old.color !== color()) call("colorTag", { name: to, color: color() });
      }
      choose(null);
    } catch (error) {
      notify(String(error));
    } finally {
      changed();
    }
  }

  function remove() {
    const tag = deleting();
    if (!tag || !flush()) return;
    try {
      call("deleteTag", { name: tag.name });
      renameInEditors(tag.name);
      choose(null);
      changed();
    } catch (error) {
      notify(String(error));
    }
  }

  return (
    <Scroll class="flex-1" style={{ backgroundColor: palette().panel }}>
      <View class="gap-5 p-7">
        <Text class="text-2xl font-bold" style={{ color: palette().ink }}>标签管理</Text>
        <View class="flex-row items-center gap-2">
          <Field id="tag-name" value={name()} placeholder="标签名" onChange={v => name.set(v)} onSubmit={submit} />
          <If when={editing()}><Button label="取消" onPress={() => choose(null)} /></If>
          <Button label={editing() ? "保存修改" : "新建标签"} primary onPress={submit} />
        </View>
        <View class="flex-row items-center gap-2">
          <Text style={{ color: palette().muted }}>标签颜色</Text>
          <Each of={colors}>{value => (
            <Press accessibilityLabel={value() ?? "默认颜色"} onPress={() => color.set(value())}
              class="size-6 items-center justify-center rounded-full"
              style={{ backgroundColor: value() ?? palette().muted }}>
              <Text class="text-white">{color() === value() ? "✓" : ""}</Text>
            </Press>
          )}</Each>
        </View>
        <If when={!tags().length}><Text style={{ color: palette().muted }}>创建标签后，可以在编辑器里为笔记分类。</Text></If>
        <Each of={tags()} key={tag => tag.id}>{tag => (
          <View class="flex-row items-center gap-3 border-t pt-3" style={{ borderColor: palette().line }}>
            <TagChip tag={tag()} selected={editing()?.id === tag().id} press={() => props.browse(tag().name)} />
            <Text class="flex-1" style={{ color: palette().muted }}>
              {deleting()?.id === tag().id ? "移除此标签？笔记会保留。" : tag().note_count + " 篇笔记"}
            </Text>
            <If when={deleting()?.id === tag().id} else={<>
              <Button label="编辑" onPress={() => choose(tag())} />
              <Button label="删除" danger onPress={() => deleting.set(tag())} />
            </>}>
              <Button label="取消删除" onPress={() => deleting.set(null)} />
              <Button label="确认移除" danger onPress={remove} />
            </If>
          </View>
        )}</Each>
      </View>
    </Scroll>
  );
}
