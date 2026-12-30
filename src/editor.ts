import { batch, signal } from "nsh";
import { call, changed, flush, notify, writers, type Note } from "./store";

const sessions = new Set<{
  note(): Note;
  sync: (note: Note) => void;
  reset: () => void;
}>();

function blank(): Note {
  return { id: 0, title: "", content: "", tags: [], created_at: "", updated_at: "" };
}

function publish(note: Note) {
  batch(() => {
    for (const other of sessions) {
      if (other.note().id === note.id) other.sync(note);
    }
    changed();
  });
}

// Each tile has its own selection. Edits to a shared note travel to its other
// views before the next keypress, with only the last writer keeping a timer.
export function createEditor() {
  const note = signal(blank());
  const dirty = signal(false);
  const failed = signal(false);
  const generation = signal(0);
  let timer: ReturnType<typeof setTimeout> | undefined;

  function sync(value: Note) {
    if (timer !== undefined) clearTimeout(timer);
    note.set(value);
    dirty.set(false);
    failed.set(false);
  }

  function save() {
    if (!dirty()) return true;
    const current = note();
    if (!current.id && !current.title.trim() && !current.content.trim()) {
      dirty.set(false);
      failed.set(false);
      return true;
    }
    try {
      const saved = call<Note>("saveNote", current);
      sync(saved);
      publish(saved);
      return true;
    } catch (error) {
      failed.set(true);
      notify("保存失败，草稿已保留 · " + String(error));
      return false;
    }
  }

  function edit(patch: Partial<Pick<Note, "content" | "title">>) {
    const draft = { ...note(), ...patch };
    batch(() => {
      sync(draft);
      if (draft.id) {
        for (const other of sessions) {
          if (other.note() !== draft && other.note().id === draft.id) other.sync(draft);
        }
      }
      dirty.set(true);
    });
    timer = setTimeout(save, 300);
  }

  function select(value: Note) {
    sync(value);
    generation.update(n => n + 1);
  }

  function open(value?: Note) {
    if (!save()) return false;
    // A list card may have been drawn before another window's debounce.
    const current = value && Array.from(sessions).find(s => s.note().id === value.id)?.note();
    select(current ?? value ?? blank());
    return true;
  }

  function remove() {
    const id = note().id;
    try {
      if (id) call("deleteNote", { id });
      for (const item of sessions) {
        if (item === session || (id && item.note().id === id)) item.reset();
      }
      changed();
    } catch (error) {
      notify(String(error));
    }
  }

  function toggleTag(name: string) {
    if (!flush()) return;
    const { id, tags } = note();
    if (!id) return notify("先输入标题或正文，再添加标签");
    const next = tags.includes(name) ? tags.filter(t => t !== name) : [...tags, name];
    try {
      call("setNoteTags", { id, tags: next });
      publish({ ...note(), tags: next });
    } catch (error) {
      notify(String(error));
    }
  }

  const session = { note, sync, reset: () => select(blank()) };
  sessions.add(session);
  writers.add(save);
  function dispose() {
    if (timer !== undefined) clearTimeout(timer);
    sessions.delete(session);
    writers.delete(save);
  }

  return { note, dirty, failed, generation, flush: save, edit, open, remove, toggleTag, dispose };
}

export type EditorState = ReturnType<typeof createEditor>;

// Called after a successful rename or removal and a flush of all drafts.
export function renameInEditors(name: string, to?: string) {
  for (const session of sessions) {
    const note = session.note();
    if (!note.tags.includes(name)) continue;
    const tags = note.tags.flatMap(tag => tag !== name ? [tag] : to ? [to] : []);
    session.sync({ ...note, tags: [...new Set(tags)] });
  }
}
