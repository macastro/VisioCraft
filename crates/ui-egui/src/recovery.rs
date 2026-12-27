//! Copies to recover: while there are unsaved changes, the drawing is also kept in a folder of
//! drafts, so that a crash or a power cut doesn't lose the work. A copy is deleted when its
//! drawing is saved or closed; the ones left behind are offered the next time.
//!
//! Only files named `vc-draft-*` are ever read or deleted here: the folder may be one the
//! person chose, with other things in it.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::VisioApp;

const PREFIX: &str = "vc-draft-";

/// The copy of this window.
#[derive(Debug)]
pub struct Draft {
    path: PathBuf,
    /// Held while the program runs: it tells the others that this copy is in use.
    lock: File,
    lock_path: PathBuf,
    /// What was kept last.
    state: Option<(usize, u64)>,
    last: f64,
}

/// A copy left by a program that didn't close.
#[derive(Clone, Debug, PartialEq)]
pub struct Left {
    pub path: PathBuf,
    /// The file the drawing came from, if it had one.
    pub from: String,
    pub age: Duration,
}

/// Where the copies are kept.
pub fn folder(app: &VisioApp) -> PathBuf {
    let own = app.ui.prefs.settings.drafts_folder.trim();
    if own.is_empty() { visiocraft_ai::keys::profile_dir().join("drafts") } else { PathBuf::from(own) }
}

impl Draft {
    pub fn begin(folder: &Path) -> std::io::Result<Draft> {
        std::fs::create_dir_all(folder)?;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
        let base = folder.join(format!("{PREFIX}{}-{now}", std::process::id()));
        let lock_path = base.with_extension("lock");
        let lock = File::create(&lock_path)?;
        lock.try_lock().map_err(|e| std::io::Error::other(e.to_string()))?;
        Ok(Draft { path: base.with_extension("vcraft"), lock, lock_path, state: None, last: 0.0 })
    }

    /// Deletes the copy: the drawing is safe elsewhere, or not wanted.
    pub fn clear(&mut self) {
        if self.state.take().is_some() {
            let _ = std::fs::remove_file(&self.path);
            let _ = std::fs::remove_file(self.path.with_extension("txt"));
        }
    }

    pub fn end(mut self) {
        self.clear();
        let _ = self.lock.unlock();
        drop(self.lock);
        let _ = std::fs::remove_file(&self.lock_path);
    }
}

fn ours(p: &Path) -> bool {
    p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(PREFIX))
}

/// Whether the program that keeps this copy is running.
fn in_use(copy: &Path) -> bool {
    match File::options().read(true).write(true).open(copy.with_extension("lock")) {
        Ok(f) => f.try_lock().is_err(),
        Err(_) => false,
    }
}

/// The copies nobody is using; the ones older than `days` are deleted instead.
pub fn left(folder: &Path, days: u32) -> Vec<Left> {
    let Ok(rd) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut out = Vec::new();
    let files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| ours(p)).take(2000).collect();
    for p in files.iter().filter(|p| p.extension().is_some_and(|e| e == "vcraft") && !in_use(p)) {
        let age = std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).unwrap_or_default();
        if age > Duration::from_secs(u64::from(days) * 86_400) {
            delete(p);
            continue;
        }
        let from: String = std::fs::read_to_string(p.with_extension("txt")).unwrap_or_default().chars().take(4096).collect();
        out.push(Left { path: p.clone(), from, age });
    }
    // Locks of programs that ended badly before keeping anything.
    for p in files.iter().filter(|p| p.extension().is_some_and(|e| e == "lock") && !p.with_extension("vcraft").exists() && !in_use(p)) {
        let _ = std::fs::remove_file(p);
    }
    out.sort_by_key(|l| l.age);
    out
}

/// Deletes one copy that was left.
pub fn delete(copy: &Path) {
    if ours(copy) && !in_use(copy) {
        for e in ["vcraft", "txt", "lock"] {
            let _ = std::fs::remove_file(copy.with_extension(e));
        }
    }
}

/// Deletes every copy nobody is using; how many there were.
pub fn delete_all(folder: &Path) -> usize {
    let list = left(folder, 36_500);
    list.iter().for_each(|l| delete(&l.path));
    list.len()
}

/// Once per frame (the desktop app): keeps a copy when it is time, and drops it once saved.
pub fn tick(app: &mut VisioApp, ctx: &egui::Context) {
    let every = f64::from(app.ui.prefs.settings.recover_minutes) * 60.0;
    let now = ctx.input(|i| i.time);
    if !app.session.dirty || every <= 0.0 {
        if let Some(d) = app.draft.as_mut() {
            d.clear();
            d.last = now;
        }
        return;
    }
    if app.draft.is_none() {
        match Draft::begin(&folder(app)) {
            Ok(d) => app.draft = Some(Draft { last: now, ..d }),
            Err(e) => {
                app.ui.prefs.settings.recover_minutes = 0;
                app.ui.status = format!(
                    "{}: {e}",
                    crate::i18n::l("The copies to recover could not be kept", "No se pudieron guardar las copias de recuperación")
                );
                app.ui.error = app.ui.status.clone();
                return;
            }
        }
    }
    let state = (app.session.journal.len(), app.session.doc.next_id);
    let Some(d) = app.draft.as_mut() else { return };
    if now - d.last < every {
        ctx.request_repaint_after(Duration::from_secs_f64((every - (now - d.last)).clamp(1.0, 60.0)));
        return;
    }
    d.last = now;
    if d.state != Some(state) {
        keep(app);
    }
}

/// Writes the copy now.
pub fn keep(app: &mut VisioApp) {
    let state = (app.session.journal.len(), app.session.doc.next_id);
    let Ok(bytes) = visiocraft_engine::cmd::file::serialize(&app.session, "vcraft") else { return };
    let from = app.session.path.clone().unwrap_or_default();
    let Some(d) = app.draft.as_mut() else { return };
    let tmp = d.path.with_extension("tmp");
    if std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, &d.path)).is_ok() {
        let _ = std::fs::write(d.path.with_extension("txt"), from);
        d.state = Some(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_copy_is_kept_offered_and_deleted() {
        let dir = std::env::temp_dir().join(format!("vc-drafts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = VisioApp::default();
        app.ui.prefs.settings.drafts_folder = dir.to_string_lossy().to_string();
        app.run("shape.add", json!({"master": "flow.process", "text": "sin guardar"})).unwrap();
        let ctx = egui::Context::default();
        let at = |app: &mut VisioApp, time: f64| {
            let mut out = ctx.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| tick(app, ui.ctx()));
            out.textures_delta.clear();
        };
        at(&mut app, 1.0);
        std::fs::write(dir.join("mío.vcraft"), "x").unwrap();
        assert_eq!(left(&dir, 14), [], "too soon");
        at(&mut app, 700.0);
        let copy = app.draft.as_ref().unwrap().path.clone();
        assert!(copy.exists());
        assert!(left(&dir, 14).is_empty(), "this program is still using it");
        // It ends badly: the copy is offered to the next one.
        let d = app.draft.take().unwrap();
        drop(d);
        let list = left(&dir, 14);
        assert_eq!(list.len(), 1);
        let doc = visiocraft_engine::cmd::io::read_any("x.vcraft", &std::fs::read(&list[0].path).unwrap()).unwrap();
        assert_eq!(doc.shape_count(), 1);
        assert_eq!(delete_all(&dir), 1);
        assert!(dir.join("mío.vcraft").exists(), "other files stay");
        // Saving deletes it.
        at(&mut app, 800.0);
        at(&mut app, 2000.0);
        let copy = app.draft.as_ref().unwrap().path.clone();
        assert!(copy.exists());
        app.session.dirty = false;
        at(&mut app, 2001.0);
        assert!(!copy.exists());
        app.draft.take().unwrap().end();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
