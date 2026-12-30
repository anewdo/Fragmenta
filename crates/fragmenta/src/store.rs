use fragmenta_core::{
    db::Db,
    model::{Note, NoteFilter},
    settings::Settings,
};
use nsh_core::prelude::*;
use std::{path::PathBuf, sync::Arc, time::Duration};

#[derive(Clone, Copy)]
pub struct State {
    pub db: Stored<Arc<Db>>,
    pub settings: Signal<Settings>,
    settings_file: Stored<PathBuf>,
    pub revision: Signal<u64>,
    pub message: Signal<String>,
    notice_timer: Stored<Option<Spawned<()>>>,
    editors: Stored<Vec<Editor>>,
}

impl State {
    pub fn open() -> Result<Self, String> {
        let path = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("settings.json");
        let settings = Settings::load(&path).map_err(|e| format!("{}\n{e}", path.display()))?;
        let db_path = settings.data_dir.join("fragmenta.db");
        let db = Db::open(&db_path).map_err(|e| format!("{}\n{e}", db_path.display()))?;
        if !path.exists() {
            settings.save(&path).map_err(|e| e.to_string())?;
        }
        Ok(Self::new(db, settings, path))
    }

    pub(crate) fn new(db: Db, settings: Settings, file: PathBuf) -> Self {
        Self {
            db: stored(Arc::new(db)),
            settings: signal(settings),
            settings_file: stored(file),
            revision: signal(0),
            message: signal(String::new()),
            notice_timer: stored(None),
            editors: stored(Vec::new()),
        }
    }

    pub fn save_settings(self, settings: Settings) -> Result<(), String> {
        let file = self.settings_file.get();
        let tmp = file.with_extension("json.tmp");
        settings.save(&tmp).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &file).map_err(|e| format!("写入设置失败，{e}"))?;
        self.settings.set(settings);
        Ok(())
    }

    pub fn changed(self) {
        self.revision.update(|r| *r += 1);
    }

    pub fn layout(self, update: impl FnOnce(&mut fragmenta_core::settings::LayoutSettings)) {
        let mut settings = self.settings.get_untracked();
        update(&mut settings.layout);
        if let Err(error) = self.save_settings(settings) {
            self.notify(error);
        }
    }
    pub fn notify(self, msg: impl Into<String>) {
        self.message.set(msg.into());
        let timer = set_timeout(Duration::from_secs(6), move || {
            self.message.set(String::new())
        });
        if let Some(old) = self.notice_timer.replace(Some(timer)) {
            old.cancel();
        }
    }

    pub fn flush(self) -> bool {
        // Try every window even when an earlier write failed.
        let mut ok = true;
        for editor in self.editors.get() {
            ok &= editor.flush(self);
        }
        ok
    }

    pub fn new_tile(self) {
        crate::tiles::open(self);
    }

    pub fn delete_note(self, id: i64) {
        if id == 0 || !self.flush() {
            return;
        }
        match self.db.get().delete_note(id) {
            Ok(()) => {
                for ed in self.for_note(id) {
                    ed.replace(blank());
                }
                self.changed();
            }
            Err(e) => self.notify(e.to_string()),
        }
    }

    pub fn refresh_tags(self) {
        match self.db.get().notes(&NoteFilter::default()) {
            Ok(notes) => {
                for ed in self.editors.get() {
                    if let Some(found) = notes.iter().find(|n| n.id == ed.id()) {
                        ed.note.update(|n| n.tags.clone_from(&found.tags));
                    }
                }
            }
            Err(e) => self.notify(e.to_string()),
        }
        self.changed();
    }

    fn for_note(self, id: i64) -> Vec<Editor> {
        self.editors
            .get()
            .into_iter()
            .filter(|e| e.id() == id)
            .collect()
    }
}

pub fn blank() -> Note {
    let now = jiff::Timestamp::now();
    Note {
        id: 0,
        title: String::new(),
        content: String::new(),
        tags: Vec::new(),
        created_at: now,
        updated_at: now,
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Editor {
    pub note: Signal<Note>,
    pub dirty: Signal<bool>,
    pub failed: Signal<bool>,
    generation: Signal<u64>,
}

impl Editor {
    pub fn new(s: State, initial: Note) -> Self {
        let ed = Self {
            note: signal(initial),
            dirty: signal(false),
            failed: signal(false),
            generation: signal(0),
        };
        s.editors.with(|all| all.push(ed));
        cleanup(move || {
            s.editors.try_with(|all| all.retain(|v| *v != ed));
        });
        // Lifetime belongs to the editor window, not to an input that may
        // disappear on a switch between Markdown source and preview.
        effect(move || {
            ed.generation.get();
            if ed.dirty.get() {
                let timer = set_timeout(Duration::from_millis(300), move || {
                    ed.flush(s);
                });
                cleanup(move || timer.cancel());
            }
        });
        ed
    }
    pub fn id(self) -> i64 {
        self.note.with_untracked(|n| n.id)
    }

    pub fn edit(self, s: State, change: impl FnOnce(&mut Note)) {
        self.note.update(change);
        self.dirty.set(true);
        self.failed.set(false);
        self.generation.update(|v| *v += 1);
        // Two windows can show one saved note. Mirror text immediately and
        // leave only the last writer's timer armed. Unsaved drafts never share.
        if self.id() != 0 {
            for peer in s.for_note(self.id()) {
                if peer != self {
                    peer.replace(self.note.get_untracked());
                }
            }
        }
    }

    fn replace(self, note: Note) {
        self.dirty.set(false);
        self.failed.set(false);
        self.note.set(note);
    }

    pub fn switch(self, s: State, note: Note) -> bool {
        if !self.flush(s) {
            return false;
        }
        if note.id != 0 && note.id == self.id() {
            return true;
        }
        let latest = if note.id == 0 {
            None
        } else {
            s.for_note(note.id)
                .first()
                .map(|peer| peer.note.get_untracked())
        };
        self.replace(latest.unwrap_or(note));
        true
    }

    pub fn flush(self, s: State) -> bool {
        if !self.dirty.get_untracked() {
            return true;
        }
        let mut n = self.note.get_untracked();
        if n.id == 0 && n.title.trim().is_empty() && n.content.trim().is_empty() {
            self.replace(n);
            return true;
        }
        if let Err(e) = s.db.get().upsert_note(&mut n) {
            self.failed.set(true);
            s.notify(format!("笔记保存失败，{e}"));
            return false;
        }
        self.replace(n.clone());
        for peer in s.for_note(n.id) {
            if peer != self {
                peer.replace(n.clone());
            }
        }
        s.changed();
        true
    }

    pub fn set_tags(self, s: State, tags: Vec<String>) {
        if !s.flush() {
            return;
        }
        if self.id() == 0 {
            s.notify("请先写下标题或正文，再添加标签");
            return;
        }
        match s.db.get().set_note_tags(self.id(), &tags) {
            Ok(()) => s.refresh_tags(),
            Err(e) => s.notify(e.to_string()),
        }
    }
}
