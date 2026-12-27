//! Command implementations, one module per area. [`registry`] registers them all.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::registry::Registry;

pub mod ai;
pub mod arrange;
pub mod board;
pub mod code;
pub mod collab;
pub mod connector;
pub mod data;
pub mod draw;
pub mod edit;
pub mod effects;
pub mod file;
pub mod format;
pub mod graphics;
pub mod handwriting;
pub mod insert;
pub mod io;
pub mod layer;
pub mod layout;
pub mod page;
pub mod plugin;
pub mod position;
pub mod process;
pub mod query;
pub mod shape;
pub mod sheet;
pub mod smart;
pub mod spell;
pub mod styles;
pub mod view;
pub mod visio;
pub mod words;

/// Commands the assistant may never run (file, print, plugins, preferences, undo, live sessions).
pub const AI_VETOED: &[&str] = &[
    "file.new",
    "file.open",
    "file.save",
    "file.saveAs",
    "file.export",
    "file.print",
    "edit.undo",
    "edit.redo",
    "plugin.run",
    "plugin.install",
    "collab.start",
    "collab.join",
    "collab.leave",
    "collab.invite",
    "history.restore",
    "prefs.set",
    "ai.apply",
    "ai.discard",
    "ai.run",
    "workflow.import",
    "insert.cad",
];

/// No parameters.
#[derive(Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct NoParams {}

/// Optional shape ids (default: the selection).
#[derive(Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct Ids {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
}

/// A boolean toggle (`value` omitted = flip).
#[derive(Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct Toggle {
    #[serde(default)]
    pub value: Option<bool>,
}

pub fn ok() -> Result<Value, crate::CmdError> {
    Ok(json!({"ok": true}))
}

/// Every command.
pub fn registry() -> Registry {
    let mut r = Registry::default();
    file::register(&mut r);
    edit::register(&mut r);
    effects::register(&mut r);
    page::register(&mut r);
    shape::register(&mut r);
    connector::register(&mut r);
    arrange::register(&mut r);
    format::register(&mut r);
    position::register(&mut r);
    styles::register(&mut r);
    layer::register(&mut r);
    layout::register(&mut r);
    query::register(&mut r);
    view::register(&mut r);
    smart::register(&mut r);
    spell::register(&mut r);
    code::register(&mut r);
    insert::register(&mut r);
    board::register(&mut r);
    data::register(&mut r);
    ai::register(&mut r);
    collab::register(&mut r);
    visio::register(&mut r);
    sheet::register(&mut r);
    plugin::register(&mut r);
    draw::register(&mut r);
    words::register(&mut r);
    graphics::register(&mut r);
    process::register(&mut r);
    r
}
