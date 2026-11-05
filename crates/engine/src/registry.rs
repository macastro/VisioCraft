//! The command registry: every user-visible action is a command with an id, labels, a ribbon
//! location, **typed parameters** (a serde struct with a JSON Schema, ADR-5) and a `run`.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{CmdError, Session};

type RunFn = Box<dyn Fn(&mut Session, Value) -> Result<Value, CmdError>>;

/// A command.
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub label_es: &'static str,
    /// Ribbon tab and group (`"Home"`, `"Tools"`); empty = not on the ribbon.
    pub tab: &'static str,
    pub group: &'static str,
    pub shortcut: Option<&'static str>,
    /// Changes the document (gets an undo step, emits operations).
    pub mutates: bool,
    pub description: &'static str,
    /// JSON Schema of the parameters.
    pub schema: Value,
    run: RunFn,
}

impl std::fmt::Debug for CommandSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommandSpec").field("id", &self.id).finish()
    }
}

impl CommandSpec {
    pub fn call(&self, s: &mut Session, params: Value) -> Result<Value, CmdError> {
        (self.run)(s, params)
    }
}

/// Metadata for registering a command.
#[derive(Clone, Copy)]
pub struct Meta {
    pub id: &'static str,
    pub label: &'static str,
    pub label_es: &'static str,
    pub tab: &'static str,
    pub group: &'static str,
    pub mutates: bool,
    pub shortcut: Option<&'static str>,
    pub description: &'static str,
}

/// Shorthand for [`Meta`]: a document-changing command.
pub const fn m(id: &'static str, label: &'static str, label_es: &'static str, tab: &'static str, group: &'static str) -> Meta {
    Meta { id, label, label_es, tab, group, mutates: true, shortcut: None, description: "" }
}

impl Meta {
    /// Read-only (no undo step).
    pub const fn ro(mut self) -> Meta {
        self.mutates = false;
        self
    }
    pub const fn key(mut self, k: &'static str) -> Meta {
        self.shortcut = Some(k);
        self
    }
    pub const fn doc(mut self, d: &'static str) -> Meta {
        self.description = d;
        self
    }
}

/// Every command, by id.
#[derive(Default, Debug)]
pub struct Registry {
    cmds: Vec<CommandSpec>,
    index: HashMap<&'static str, usize>,
}

impl Registry {
    /// Registers a command whose params deserialize into `P`.
    pub fn add<P, F>(&mut self, meta: Meta, f: F)
    where
        P: DeserializeOwned + JsonSchema + 'static,
        F: Fn(&mut Session, P) -> Result<Value, CmdError> + 'static,
    {
        let schema = serde_json::to_value(schemars::schema_for!(P)).unwrap_or(Value::Null);
        let run: RunFn = Box::new(move |s, v| {
            let v = if v.is_null() { Value::Object(Default::default()) } else { v };
            let p: P = serde_json::from_value(v).map_err(|e| CmdError::Params(format!("{}: {e}", meta.id)))?;
            f(s, p)
        });
        let spec = CommandSpec {
            id: meta.id,
            label: meta.label,
            label_es: meta.label_es,
            tab: meta.tab,
            group: meta.group,
            shortcut: meta.shortcut,
            mutates: meta.mutates,
            description: meta.description,
            schema,
            run,
        };
        if let Some(i) = self.index.get(meta.id) {
            if let Some(slot) = self.cmds.get_mut(*i) {
                *slot = spec;
            }
            return;
        }
        self.index.insert(meta.id, self.cmds.len());
        self.cmds.push(spec);
    }

    pub fn get(&self, id: &str) -> Option<&CommandSpec> {
        self.index.get(id).and_then(|i| self.cmds.get(*i))
    }

    pub fn all(&self) -> &[CommandSpec] {
        &self.cmds
    }

    /// The command list for agents: id, label, description and parameter schema.
    pub fn describe(&self) -> Value {
        Value::Array(
            self.cmds
                .iter()
                .map(|c| {
                    serde_json::json!({
                        "id": c.id, "label": c.label, "label_es": c.label_es, "tab": c.tab, "group": c.group,
                        "mutates": c.mutates, "shortcut": c.shortcut, "description": c.description, "params": c.schema,
                    })
                })
                .collect(),
        )
    }
}
