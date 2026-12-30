import { cleanup, computed, Image, type InputRef, List, openUrl, Scroll, signal, Text, View } from "nsh";
import { Button as Press, Input, ResizablePanel, ResizablePanelGroup, TextView } from "nsh/base";
import { FileDialog } from "nsh/desktop";
import { readFile } from "fs/promises";
import type { EditorState } from "./editor";
import { call, notify, revision, saveSettings, settings, type Note } from "./store";
import { TagChip, useTags } from "./Tags";
import { Button, Field, palette } from "./ui";

const sorts = [
  { value: "UpdatedAt", label: "最近修改" },
  { value: "CreatedAt", label: "最近创建" },
  { value: "Title", label: "按标题" },
];

function shortDate(value: string) {
  const date = new Date(value);
  const two = (n: number) => String(n).padStart(2, "0");
  return two(date.getMonth() + 1) + "/" + two(date.getDate()) + " " + two(date.getHours()) + ":" + two(date.getMinutes());
}

interface EditorProps {
  ed: EditorState;
  compact?: boolean;
}

export function NoteList(props: EditorProps & { onOpen?: () => void; filter?: string }) {
  const ed = props.ed;
  const query = signal("");
  const filters = signal<string[]>(props.filter ? [props.filter] : []);
  const expanded = signal(!!props.filter);
  const sort = signal(0);
  const tags = useTags();
  const results = computed(() => {
    revision();
    try {
      const notes = call<Note[]>("notes", { query: query(), tags: filters(), sort: sorts[sort()].value });
      return { notes, error: "" };
    } catch (error) {
      return { notes: [], error: String(error) };
    }
  });

  function toggle(name: string) {
    filters.update(all => all.includes(name) ? all.filter(t => t !== name) : [...all, name]);
  }

  return (
    <View class="flex-1" style={{ backgroundColor: palette().panel }}>
      <View class="gap-3 border-b p-3" style={{ borderColor: palette().line }}>
        <View class="flex-row items-center gap-2">
          <Field id="note-search" value={query()} placeholder="搜索标题或正文" onChange={v => query.set(v)} />
          <Button label="新建" primary onPress={() => { if (ed.open()) props.onOpen?.(); }} />
        </View>
        <View class="flex-row items-center justify-between">
          <Press onPress={() => sort.update(i => (i + 1) % sorts.length)}>
            <Text style={{ color: palette().muted, fontSize: 13 }}>{sorts[sort()].label + "  ↓"}</Text>
          </Press>
          <Text style={{ color: palette().muted, fontSize: 12 }}>{results().notes.length + " 篇"}</Text>
          <Press onPress={() => expanded.set(!expanded())}>
            <Text style={{ color: palette().accent, fontSize: 13 }}>
              {expanded() ? "收起筛选" : "筛选" + (filters().length ? " · " + filters().length : "")}
            </Text>
          </Press>
        </View>
        <If when={expanded()}>
          <Scroll style={{ maxHeight: 145 }}>
            <View class="flex-row flex-wrap items-center gap-1.5">
              <Each of={tags()} key={tag => tag.id}>{tag => (
                <TagChip tag={tag()} selected={filters().includes(tag().name)} press={() => toggle(tag().name)} />
              )}</Each>
              <Button label="清空筛选" onPress={() => { query.set(""); filters.set([]); }} />
            </View>
          </Scroll>
        </If>
      </View>
      <If when={!results().notes.length}>
        <Text class="p-5" style={{ color: palette().muted, fontSize: 14 }}>
          {results().error || (query() || filters().length ? "没有符合条件的笔记" : "在编辑器中写下第一篇笔记。")}
        </Text>
      </If>
      <List testID={props.compact ? "tile-list" : "note-list"} each={results().notes}
        keyExtractor={item => String(item.id)} class="flex-1" estimatedItemSize={105}>
        {item => (
          <Press class="gap-2 border-b px-4 py-3 hover:opacity-80" onPress={() => {
            if (ed.open(item())) props.onOpen?.();
          }} style={{ backgroundColor: ed.note().id === item().id ? palette().soft : palette().panel,
            borderColor: palette().line }}>
            <Text style={{ color: palette().ink, fontWeight: 600, numberOfLines: 1,
              fontSize: props.compact ? settings().tile_font_px : settings().editor_font_px }}>
              {item().title || "无标题"}
            </Text>
            <Text style={{ color: palette().muted, fontSize: 13, numberOfLines: 2, lineHeight: 19 }}>
              {item().content.slice(0, 150).replace(/\s+/g, " ") || "暂无正文"}
            </Text>
            <Text style={{ color: palette().muted, numberOfLines: 1, fontSize: 12 }}>
              {shortDate(sort() === 1 ? item().created_at : item().updated_at) + "   " + item().tags.map(t => "#" + t).join("  ")}
            </Text>
          </Press>
        )}
      </List>
    </View>
  );
}

function Photo(props: { src: string; alt?: string }) {
  const uri = computed(() => {
    settings().data_dir;
    return call<string | null>("imageData", { src: props.src });
  });
  return (
    <If when={uri()} else={<Text style={{ color: palette().muted }}>{props.alt || "无法显示图片"}</Text>}>
      <Image testID="gallery-image" src={uri() ?? ""} style={{ width: "100%", height: 220, objectFit: "contain" }} />
    </If>
  );
}

const extensions = ["png", "jpg", "jpeg", "gif", "bmp", "webp"];

export function Editor(props: EditorProps) {
  const ed = props.ed;
  const compact = !!props.compact;
  const size = () => compact ? settings().tile_font_px : settings().editor_font_px;
  const family = () => (compact ? settings().tile_font_family : settings().editor_font_family) ?? undefined;
  const typography = () => ({
    fontFamily: family(), fontSize: size(), color: palette().ink,
    lineHeight: size() * (compact ? settings().tile_line_height : settings().editor_line_height),
  });
  const preview = signal(false);
  const tagging = signal(false);
  const confirming = signal<number | null>(null);
  const tags = useTags();
  let input: InputRef | undefined;

  async function insertImage(file?: File) {
    const generation = ed.generation();
    try {
      const path = file ? null : await FileDialog.openFile({ title: "插入图片", filters: [{ name: "图片", extensions }] });
      if (!path && !file) return;
      const bytes = file ? new Uint8Array(await file.arrayBuffer()) : await readFile(path!);
      const mime = file?.type || "image/" + (file?.name ?? path ?? "").split(".").pop()!.toLowerCase();
      if (ed.generation() !== generation || !input) return;
      const src = call<string>("importImage", { mime, base64: Buffer.from(bytes).toString("base64") });
      input.insertText("![图片](" + src + ")");
    } catch (error) {
      notify("插入图片失败 · " + String(error));
    }
  }

  function Source() {
    cleanup(() => { input = undefined; });
    return (
      <Input ref={node => { input = node; }} testID={compact ? "tile-body" : "note-body"}
        multiline autoFocus={compact} placeholder="写下此刻的想法…"
        value={ed.note().content} onChange={({ value }) => ed.edit({ content: value })}
        onPaste={({ files, tooLarge }) => {
          for (const file of files) {
            if (file.type.startsWith("image/") || (!file.type && extensions.includes(file.name.split(".").pop()!.toLowerCase()))) {
              void insertImage(file);
            }
          }
          if (tooLarge.length) notify("图片过大，请从文件插入");
        }}
        class="flex-1" style={{ ...typography(), textAlignVertical: "top", padding: compact ? 12 : 22,
          placeholderColor: palette().muted, backgroundColor: palette().panel }} />
    );
  }

  function Preview() {
    return (
      <Scroll class="flex-1" style={{ backgroundColor: palette().panel }}>
        <View class="p-5">
          <TextView markdown={ed.note().content} styles={{ root: typography() }}
            renderImage={image => <Photo src={image.src} alt={image.alt} />}
            onLinkPress={({ url }) => { if (/^https?:\/\//i.test(url)) void openUrl(url).catch(e => notify(String(e))); }} />
        </View>
      </Scroll>
    );
  }

  return (
    <View class="flex-1" style={{ backgroundColor: palette().panel }}>
      <View class="border-b" style={{ borderColor: palette().line, padding: compact ? 8 : 16, gap: compact ? 6 : 12 }}>
        <Input testID={compact ? "tile-title" : "note-title"} placeholder="无标题" value={ed.note().title}
          onChange={({ value }) => ed.edit({ title: value })} onSubmit={() => input?.focus()}
          style={{ color: palette().ink, fontSize: size() + (compact ? 2 : 7), fontWeight: 600,
            fontFamily: family(), placeholderColor: palette().muted, padding: 4 }} />
        <View class="flex-row flex-wrap items-center gap-1.5">
          <Button label={preview() ? "编辑" : "预览"} primary={preview()} onPress={() => preview.set(!preview())} />
          <Button label="图片" disabled={compact && preview()} onPress={() => void insertImage()} />
          <Button label={compact ? "标签" : "添加标签"} primary={tagging()} onPress={() => tagging.set(!tagging())} />
          <If when={!compact}>
            <View class="flex-1" />
            <Button label="保存" onPress={() => { if (ed.flush()) notify(ed.note().id ? "已保存" : "请输入标题或正文"); }} />
          </If>
          <If when={!!ed.note().id}>
            <Button label="删除" danger onPress={() => confirming.set(ed.note().id)} />
          </If>
        </View>
        <If when={confirming() === ed.note().id}>
          <View class="flex-row flex-wrap items-center gap-2">
            <Text style={{ color: palette().danger }}>删除这篇笔记？</Text>
            <Button label="取消" onPress={() => confirming.set(null)} />
            <Button label="确认删除" danger onPress={() => { ed.remove(); confirming.set(null); }} />
          </View>
        </If>
        <If when={tagging() || (!compact && ed.note().tags.length > 0)}>
          <Scroll style={{ maxHeight: compact ? 70 : 118 }}>
            <View class="flex-row flex-wrap gap-2">
              <Each of={tags().filter(t => tagging() || ed.note().tags.includes(t.name))} key={tag => tag.id}>
                {tag => <TagChip tag={tag()} selected={ed.note().tags.includes(tag().name)} press={() => ed.toggleTag(tag().name)} />}
              </Each>
              <If when={!tags().length}><Text style={{ color: palette().muted }}>请到主窗口的标签页创建标签</Text></If>
            </View>
          </Scroll>
        </If>
      </View>
      <If when={preview()} else={<Source />}>
        <If when={compact} else={
          <ResizablePanelGroup class="flex-1" handleStyle={{ backgroundColor: palette().line }}>
            <ResizablePanel fixed minSize={160} size={settings().layout.editor_source_width}
              onResize={({ size }) => saveSettings({ layout: { ...settings().layout, editor_source_width: size } })}>
              <Source />
            </ResizablePanel>
            <ResizablePanel minSize={160}><Preview /></ResizablePanel>
          </ResizablePanelGroup>
        }>
          <Preview />
        </If>
      </If>
      <If when={!compact}>
        <View class="flex-row justify-between border-t px-5 py-3" style={{ borderColor: palette().line }}>
          <Text style={{ color: palette().muted, fontSize: 12 }}>{ed.note().content.length + " 字符"}</Text>
          <Text style={{ color: ed.failed() ? palette().danger : palette().muted, fontSize: 12 }}>
            {ed.failed() ? "保存失败，请重试" : ed.dirty() ? "待保存" : ed.note().id ? "已保存 · " + shortDate(ed.note().updated_at) : "输入后自动保存"}
          </Text>
        </View>
      </If>
    </View>
  );
}
