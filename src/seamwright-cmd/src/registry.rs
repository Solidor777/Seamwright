// SPDX-License-Identifier: GPL-3.0-only
//! The registry: everything the loaded mods contribute, and the interface they register through.
//!
//! A built-in feature and a third-party mod register the same way: each is a `Mod` with a
//! namespace, and every id it registers lies in that namespace. The registry is built once and
//! never changes afterwards.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use seamwright_doc::{
    Catalog, CatalogError, KindId, KindSchema, Message, NameError, Namespace, ParamSchema,
    QualifiedName, SectionMigration, SectionSchema,
};

use crate::{
    AfterEditFn, CommandDef, CommandId, DeleteRule, FormatDef, FormatDirection, FormatId, PanelDef,
    PanelId, ToolDef, ToolId,
};

#[cfg(test)]
mod tests;

/// Why a registry cannot be built.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::{Mod, Registrar, Registry, RegistryError};
///
/// struct Unnamed;
///
/// impl Mod for Unnamed {
///     fn namespace(&self) -> &str {
///         "Not A Namespace"
///     }
///
///     fn register(&self, _registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
///         Ok(())
///     }
/// }
///
/// let error = Registry::from_mods([&Unnamed as &dyn Mod]).unwrap_err();
/// assert!(matches!(error, RegistryError::InvalidNamespace { .. }));
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RegistryError {
    /// A mod's namespace is not a valid namespace.
    #[error("`{namespace}` is not a valid mod namespace: {error}")]
    InvalidNamespace {
        /// The text the mod gave.
        namespace: String,
        /// Why it is not a namespace.
        error: NameError,
    },
    /// Two mods share a namespace.
    #[error("the mod `{0}` is added twice")]
    DuplicateMod(Namespace),
    /// A mod registered an id outside its own namespace.
    #[error("`{id}` is outside the namespace `{namespace}` of the mod registering it")]
    OutsideNamespace {
        /// The registering mod's namespace.
        namespace: Namespace,
        /// The id given.
        id: String,
    },
    /// An id is registered twice in one table.
    #[error("the {what} `{id}` is registered twice")]
    Duplicate {
        /// One of `command`, `tool`, `panel`, `format`, `message`, `delete rule`, `cloth solver`.
        what: &'static str,
        /// The repeated id.
        id: String,
    },
    /// A section or kind was refused by the schema catalog.
    #[error("{0}")]
    Catalog(CatalogError),
    /// A kind, command or tool has parameters and no property groups.
    #[error("the schema of `{id}` has parameters and no property groups")]
    UngroupedParams {
        /// The id of the kind, command or tool.
        id: String,
    },
    /// A tool names a command that is not registered.
    #[error("the tool `{tool}` runs the command `{command}`, which is not registered")]
    ToolCommandMissing {
        /// The tool.
        tool: ToolId,
        /// The command it names.
        command: CommandId,
    },
    /// A delete rule names a kind that is not registered.
    #[error("the delete rule names the kind `{0}`, which is not registered")]
    UnknownKind(KindId),
    /// A file format's definition is malformed.
    #[error("the format `{format}` is invalid: {reason}")]
    InvalidFormat {
        /// The format.
        format: FormatId,
        /// One of `no_extensions`, `invalid_extension`, `no_codec`.
        reason: &'static str,
    },
    /// A mod's own `register` refused. The message is in the mod's namespace.
    #[error("the mod `{namespace}` failed to register: {}", .message.key())]
    Mod {
        /// The mod.
        namespace: Namespace,
        /// The mod's reason.
        message: Message,
    },
}

/// A unit of features: a namespace and what it registers.
///
/// The built-in features are mods like any other, so a third-party mod can do whatever a
/// built-in one does.
pub trait Mod {
    /// The mod's namespace. Every id the mod registers lies in it.
    fn namespace(&self) -> &str;

    /// Registers the mod's sections, kinds, commands and messages.
    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError>;
}

/// The English text of one message key.
///
/// `english` may hold `{name}` placeholders, one per argument name. The engine stores the text
/// and does not parse it.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::MessageDef;
/// use seamwright_doc::QualifiedName;
///
/// let key = QualifiedName::parse("notes.refused").unwrap();
/// let message = MessageDef::new(key, "The note {name} was refused.");
/// assert_eq!(message.english, "The note {name} was refused.");
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct MessageDef {
    /// The key messages are produced with.
    pub key: QualifiedName,
    /// The English text.
    pub english: String,
}

impl MessageDef {
    /// The English text `english` for the key `key`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::MessageDef;
    /// use seamwright_doc::QualifiedName;
    ///
    /// let key = QualifiedName::parse("notes.refused").unwrap();
    /// assert_eq!(MessageDef::new(key.clone(), "Refused.").key, key);
    /// ```
    pub fn new(key: QualifiedName, english: &str) -> MessageDef {
        MessageDef {
            key,
            english: english.to_owned(),
        }
    }
}

/// Registered items of one type, in registration order, with a lookup by key.
#[derive(Debug, Clone)]
struct Table<K, V> {
    /// The items, in registration order.
    items: Vec<V>,
    /// The position of each item in `items`, by key.
    index: BTreeMap<K, usize>,
}

impl<K, V> Default for Table<K, V> {
    fn default() -> Table<K, V> {
        Table {
            items: Vec::new(),
            index: BTreeMap::new(),
        }
    }
}

impl<K: Ord, V> Table<K, V> {
    /// Whether an item has the key `key`.
    fn contains(&self, key: &K) -> bool {
        self.index.contains_key(key)
    }

    /// Adds `item` under `key`. The caller has checked that the key is free.
    fn push(&mut self, key: K, item: V) {
        self.index.insert(key, self.items.len());
        self.items.push(item);
    }

    /// The item with the key `key`.
    fn get(&self, key: &K) -> Option<&V> {
        self.items.get(*self.index.get(key)?)
    }

    /// The items, in registration order.
    fn iter(&self) -> impl Iterator<Item = &V> {
        self.items.iter()
    }
}

/// Collects what mods register, then freezes it into a `Registry`.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::RegistryBuilder;
///
/// let registry = RegistryBuilder::new().build().unwrap();
/// assert_eq!(registry.commands().count(), 0);
/// ```
#[derive(Debug, Default)]
pub struct RegistryBuilder {
    /// The sections and kinds registered so far.
    catalog: Catalog,
    /// The namespaces of the mods added so far, in order.
    namespaces: Vec<Namespace>,
    /// The commands registered so far.
    commands: Table<CommandId, CommandDef>,
    /// The tools registered so far.
    tools: Table<ToolId, ToolDef>,
    /// The panels registered so far.
    panels: Table<PanelId, PanelDef>,
    /// The file formats registered so far.
    formats: Table<FormatId, FormatDef>,
    /// The messages registered so far.
    messages: Table<QualifiedName, MessageDef>,
    /// The delete rules registered so far, in order.
    delete_rules: Vec<DeleteRule>,
    /// The position in `delete_rules` of the rule of each kind.
    delete_by_kind: BTreeMap<KindId, usize>,
    /// The after-edit rules registered so far, in order.
    after_edit_rules: AfterEditRules,
}

impl RegistryBuilder {
    /// An empty builder.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::RegistryBuilder;
    ///
    /// assert_eq!(RegistryBuilder::new().build().unwrap().namespaces().count(), 0);
    /// ```
    pub fn new() -> RegistryBuilder {
        RegistryBuilder::default()
    }

    /// Adds a mod: checks its namespace and lets it register.
    ///
    /// When this fails, the builder may hold part of what the mod registered and is to be
    /// dropped.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Mod, Registrar, RegistryBuilder, RegistryError};
    ///
    /// struct Notes;
    ///
    /// impl Mod for Notes {
    ///     fn namespace(&self) -> &str {
    ///         "notes"
    ///     }
    ///
    ///     fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    ///         registrar.section(1, None)
    ///     }
    /// }
    ///
    /// let mut builder = RegistryBuilder::new();
    /// builder.add(&Notes).unwrap();
    /// assert!(matches!(builder.add(&Notes), Err(RegistryError::DuplicateMod(_))));
    /// ```
    pub fn add(&mut self, a_mod: &dyn Mod) -> Result<(), RegistryError> {
        let text = a_mod.namespace();
        let namespace = Namespace::new(text).map_err(|error| RegistryError::InvalidNamespace {
            namespace: text.to_owned(),
            error,
        })?;
        if self.namespaces.contains(&namespace) {
            return Err(RegistryError::DuplicateMod(namespace));
        }
        self.namespaces.push(namespace.clone());
        a_mod.register(&mut Registrar {
            namespace,
            builder: self,
        })
    }

    /// Freezes what the mods registered.
    ///
    /// A tool may issue a command of another mod, so the commands tools name are checked here,
    /// once every mod has registered.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::RegistryBuilder;
    ///
    /// let registry = RegistryBuilder::new().build().unwrap();
    /// assert_eq!(registry.catalog().kinds().count(), 0);
    /// ```
    pub fn build(self) -> Result<Registry, RegistryError> {
        let orphan = self
            .tools
            .iter()
            .find(|tool| !self.commands.contains(&tool.command));
        if let Some(tool) = orphan {
            return Err(RegistryError::ToolCommandMissing {
                tool: tool.id.clone(),
                command: tool.command.clone(),
            });
        }
        Ok(Registry {
            catalog: Arc::new(self.catalog),
            namespaces: self.namespaces,
            commands: self.commands,
            tools: self.tools,
            panels: self.panels,
            formats: self.formats,
            messages: self.messages,
            delete_rules: self.delete_rules,
            delete_by_kind: self.delete_by_kind,
            after_edit_rules: self.after_edit_rules,
        })
    }
}

/// The after-edit rules in registration order. Closures have no text form, so it prints a count.
#[derive(Default)]
struct AfterEditRules(Vec<AfterEditFn>);

impl fmt::Debug for AfterEditRules {
    /// Prints the number of rules.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} after-edit rules", self.0.len())
    }
}

/// What one mod registers through. Every id it is given must lie in the mod's namespace.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::{CommandDef, CommandId, Mod, Registrar, Registry, RegistryError};
///
/// struct Trespass;
///
/// impl Mod for Trespass {
///     fn namespace(&self) -> &str {
///         "mine"
///     }
///
///     fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
///         let theirs = CommandId::parse("theirs.run").unwrap();
///         registrar.command(CommandDef::new(theirs, "Run", |_, _| Ok(())))
///     }
/// }
///
/// let error = Registry::from_mods([&Trespass as &dyn Mod]).unwrap_err();
/// assert!(matches!(error, RegistryError::OutsideNamespace { .. }));
/// ```
#[derive(Debug)]
pub struct Registrar<'a> {
    /// The registering mod's namespace.
    namespace: Namespace,
    /// The builder the mod registers into.
    builder: &'a mut RegistryBuilder,
}

impl Registrar<'_> {
    /// Refuses a schema that has parameters and no property groups. `id` is the id of the kind,
    /// command or tool that owns it.
    fn check_grouped(schema: &ParamSchema, id: &dyn ToString) -> Result<(), RegistryError> {
        if schema.defs().is_empty() || !schema.groups().is_empty() {
            return Ok(());
        }
        Err(RegistryError::UngroupedParams { id: id.to_string() })
    }

    /// Checks that `namespace` is the registering mod's. `id` is the id being registered.
    fn check_namespace(
        &self,
        namespace: &Namespace,
        id: &dyn ToString,
    ) -> Result<(), RegistryError> {
        if *namespace == self.namespace {
            return Ok(());
        }
        Err(RegistryError::OutsideNamespace {
            namespace: self.namespace.clone(),
            id: id.to_string(),
        })
    }

    /// The registering mod's namespace.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Mod, Registrar, Registry, RegistryError};
    ///
    /// struct Notes;
    ///
    /// impl Mod for Notes {
    ///     fn namespace(&self) -> &str {
    ///         "notes"
    ///     }
    ///
    ///     fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    ///         assert_eq!(registrar.namespace().as_str(), "notes");
    ///         Ok(())
    ///     }
    /// }
    ///
    /// assert!(Registry::from_mods([&Notes as &dyn Mod]).is_ok());
    /// ```
    pub fn namespace(&self) -> &Namespace {
        &self.namespace
    }

    /// Defines the mod's section of a document at the layout version `version`, with the
    /// migration from older versions if the mod has one. A mod defines its section before its
    /// kinds.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Mod, Registrar, Registry, RegistryError};
    /// use seamwright_doc::Namespace;
    ///
    /// struct Notes;
    ///
    /// impl Mod for Notes {
    ///     fn namespace(&self) -> &str {
    ///         "notes"
    ///     }
    ///
    ///     fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    ///         registrar.section(3, None)
    ///     }
    /// }
    ///
    /// let registry = Registry::from_mods([&Notes as &dyn Mod]).unwrap();
    /// let notes = Namespace::new("notes").unwrap();
    /// assert_eq!(registry.catalog().section(&notes).map(|section| section.version), Some(3));
    /// ```
    pub fn section(
        &mut self,
        version: u32,
        migrate: Option<SectionMigration>,
    ) -> Result<(), RegistryError> {
        let section = SectionSchema {
            migrate,
            ..SectionSchema::new(self.namespace.clone(), version)
        };
        let catalog = &mut self.builder.catalog;
        catalog.add_section(section).map_err(RegistryError::Catalog)
    }

    /// Defines an object kind.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Mod, Registrar, Registry, RegistryError};
    /// use seamwright_doc::{KindId, KindSchema, ParamSchema};
    ///
    /// struct Notes;
    ///
    /// impl Mod for Notes {
    ///     fn namespace(&self) -> &str {
    ///         "notes"
    ///     }
    ///
    ///     fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    ///         let id = KindId::parse("notes.note").unwrap();
    ///         registrar.section(1, None)?;
    ///         registrar.kind(KindSchema { id, label: "Note".into(), params: ParamSchema::empty() })
    ///     }
    /// }
    ///
    /// let registry = Registry::from_mods([&Notes as &dyn Mod]).unwrap();
    /// assert_eq!(registry.catalog().kinds().count(), 1);
    /// ```
    pub fn kind(&mut self, kind: KindSchema) -> Result<(), RegistryError> {
        self.check_namespace(kind.id.namespace(), &kind.id)?;
        Self::check_grouped(&kind.params, &kind.id)?;
        let catalog = &mut self.builder.catalog;
        catalog.add_kind(kind).map_err(RegistryError::Catalog)
    }

    /// Registers a command. Its id becomes a message key whose English text is its label, so a
    /// command and a message cannot share a key.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId, Mod, Registrar, Registry, RegistryError};
    ///
    /// struct Notes;
    ///
    /// impl Mod for Notes {
    ///     fn namespace(&self) -> &str {
    ///         "notes"
    ///     }
    ///
    ///     fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    ///         let clear = CommandId::parse("notes.clear").unwrap();
    ///         registrar.command(CommandDef::new(clear, "Clear notes", |_, _| Ok(())))
    ///     }
    /// }
    ///
    /// let registry = Registry::from_mods([&Notes as &dyn Mod]).unwrap();
    /// let clear = CommandId::parse("notes.clear").unwrap();
    /// assert_eq!(registry.message(clear.name()).map(|m| m.english.as_str()), Some("Clear notes"));
    /// ```
    pub fn command(&mut self, command: CommandDef) -> Result<(), RegistryError> {
        self.check_namespace(command.id.namespace(), &command.id)?;
        Self::check_grouped(&command.params, &command.id)?;
        if self.builder.commands.contains(&command.id) {
            return Err(RegistryError::Duplicate {
                what: "command",
                id: command.id.to_string(),
            });
        }
        self.message(MessageDef::new(command.id.name().clone(), &command.label))?;
        self.builder.commands.push(command.id.clone(), command);
        Ok(())
    }

    /// Registers a tool. The command it names may belong to any mod, and need not be registered
    /// yet.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{
    ///     CommandDef, CommandId, Mod, PointerInput, Preview, Prompt, Registrar, Registry,
    ///     RegistryError, Tool, ToolDef, ToolError, ToolId, ToolInput, ToolStep, ToolView,
    /// };
    /// use seamwright_doc::{Message, ParamSchema, ParamValues};
    ///
    /// struct Stamp;
    ///
    /// impl Tool for Stamp {
    ///     fn prompt(&self) -> Prompt {
    ///         Prompt { message: Message::parse("marks.pick").unwrap(), accepts: Vec::new() }
    ///     }
    ///
    ///     fn preview(&self, _view: &ToolView<'_>, _pointer: &PointerInput) -> Preview {
    ///         Preview::default()
    ///     }
    ///
    ///     fn input(&mut self, _view: &ToolView<'_>, _input: ToolInput) -> Result<ToolStep, ToolError> {
    ///         Ok(ToolStep::Finish(ParamValues::new()))
    ///     }
    /// }
    ///
    /// struct Marks;
    ///
    /// impl Mod for Marks {
    ///     fn namespace(&self) -> &str {
    ///         "marks"
    ///     }
    ///
    ///     fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    ///         let add = CommandId::parse("marks.add").unwrap();
    ///         registrar.tool(ToolDef {
    ///             id: ToolId::parse("marks.stamp").unwrap(),
    ///             label: "Stamp".into(),
    ///             default_shortcut: None,
    ///             options: ParamSchema::empty(),
    ///             values: ParamSchema::empty(),
    ///             places_at_pointer: false,
    ///             tip: String::new(),
    ///             escape_steps_back: false,
    ///             finishes_without_click: |_| false,
    ///             command: add.clone(),
    ///             create: Arc::new(|_options| Box::new(Stamp)),
    ///         })?;
    ///         registrar.command(CommandDef::new(add, "Add mark", |_, _| Ok(())))
    ///     }
    /// }
    ///
    /// let registry = Registry::from_mods([&Marks as &dyn Mod]).unwrap();
    /// assert!(registry.tool(&ToolId::parse("marks.stamp").unwrap()).is_some());
    /// ```
    pub fn tool(&mut self, tool: ToolDef) -> Result<(), RegistryError> {
        self.check_namespace(tool.id.namespace(), &tool.id)?;
        Self::check_grouped(&tool.options, &tool.id)?;
        Self::check_grouped(&tool.values, &tool.id)?;
        if self.builder.tools.contains(&tool.id) {
            return Err(RegistryError::Duplicate {
                what: "tool",
                id: tool.id.to_string(),
            });
        }
        self.builder.tools.push(tool.id.clone(), tool);
        Ok(())
    }

    /// Registers a panel.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{
    ///     DockSide, Mod, PanelContent, PanelDef, PanelId, Registrar, Registry, RegistryError,
    /// };
    ///
    /// struct Notes;
    ///
    /// impl Mod for Notes {
    ///     fn namespace(&self) -> &str {
    ///         "notes"
    ///     }
    ///
    ///     fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    ///         registrar.panel(PanelDef {
    ///             id: PanelId::parse("notes.list").unwrap(),
    ///             label: "Notes".into(),
    ///             tip: String::new(),
    ///             default_dock: DockSide::Left,
    ///             build: Arc::new(|_session| PanelContent { items: Vec::new() }),
    ///         })
    ///     }
    /// }
    ///
    /// let registry = Registry::from_mods([&Notes as &dyn Mod]).unwrap();
    /// assert_eq!(registry.panels().count(), 1);
    /// ```
    pub fn panel(&mut self, panel: PanelDef) -> Result<(), RegistryError> {
        self.check_namespace(panel.id.namespace(), &panel.id)?;
        if self.builder.panels.contains(&panel.id) {
            return Err(RegistryError::Duplicate {
                what: "panel",
                id: panel.id.to_string(),
            });
        }
        self.builder.panels.push(panel.id.clone(), panel);
        Ok(())
    }

    /// Registers a file format. It needs at least one extension, each in lowercase ASCII
    /// letters and digits, and a reader or a writer.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{FormatDef, FormatId, Mod, Registrar, Registry, RegistryError};
    /// use seamwright_doc::native;
    ///
    /// struct Notes;
    ///
    /// impl Mod for Notes {
    ///     fn namespace(&self) -> &str {
    ///         "notes"
    ///     }
    ///
    ///     fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    ///         registrar.format(FormatDef {
    ///             id: FormatId::parse("notes.archive").unwrap(),
    ///             label: "Notes archive".into(),
    ///             extensions: vec![".notes".into()],
    ///             reader: Some(Arc::new(native::read)),
    ///             writer: None,
    ///         })
    ///     }
    /// }
    ///
    /// let error = Registry::from_mods([&Notes as &dyn Mod]).unwrap_err();
    /// assert!(matches!(error, RegistryError::InvalidFormat { reason: "invalid_extension", .. }));
    /// ```
    pub fn format(&mut self, format: FormatDef) -> Result<(), RegistryError> {
        self.check_namespace(format.id.namespace(), &format.id)?;
        if let Some(reason) = format.fault() {
            return Err(RegistryError::InvalidFormat {
                format: format.id,
                reason,
            });
        }
        if self.builder.formats.contains(&format.id) {
            return Err(RegistryError::Duplicate {
                what: "format",
                id: format.id.to_string(),
            });
        }
        self.builder.formats.push(format.id.clone(), format);
        Ok(())
    }

    /// Registers the English text of a message key.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{MessageDef, Mod, Registrar, Registry, RegistryError};
    /// use seamwright_doc::QualifiedName;
    ///
    /// struct Notes;
    ///
    /// impl Mod for Notes {
    ///     fn namespace(&self) -> &str {
    ///         "notes"
    ///     }
    ///
    ///     fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    ///         let key = QualifiedName::parse("notes.refused").unwrap();
    ///         registrar.message(MessageDef::new(key, "The note was refused."))
    ///     }
    /// }
    ///
    /// let registry = Registry::from_mods([&Notes as &dyn Mod]).unwrap();
    /// assert_eq!(registry.messages().count(), 1);
    /// ```
    pub fn message(&mut self, message: MessageDef) -> Result<(), RegistryError> {
        self.check_namespace(message.key.namespace(), &message.key)?;
        if self.builder.messages.contains(&message.key) {
            return Err(RegistryError::Duplicate {
                what: "message",
                id: message.key.to_string(),
            });
        }
        self.builder.messages.push(message.key.clone(), message);
        Ok(())
    }

    /// Registers the rule that deletes the objects of each kind in `rule.kinds`. Each kind lies
    /// in the mod's namespace, is already registered, and has no rule yet; when one is not, no
    /// kind of the rule gets it.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{DeleteRule, Mod, Registrar, Registry, RegistryError};
    /// use seamwright_doc::{KindId, KindSchema, ParamSchema};
    ///
    /// struct Notes;
    ///
    /// impl Mod for Notes {
    ///     fn namespace(&self) -> &str {
    ///         "notes"
    ///     }
    ///
    ///     fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    ///         registrar.section(1, None)?;
    ///         let note = KindId::parse("notes.note").unwrap();
    ///         registrar.kind(KindSchema {
    ///             id: note.clone(),
    ///             label: "Note".into(),
    ///             params: ParamSchema::empty(),
    ///         })?;
    ///         registrar.delete_rule(DeleteRule::new(vec![note], |_tx, _objects, _params| Ok(())))
    ///     }
    /// }
    ///
    /// let registry = Registry::from_mods([&Notes as &dyn Mod]).unwrap();
    /// assert_eq!(registry.delete_rules().count(), 1);
    /// ```
    pub fn delete_rule(&mut self, rule: DeleteRule) -> Result<(), RegistryError> {
        for kind in &rule.kinds {
            self.check_namespace(kind.namespace(), kind)?;
            if self.builder.catalog.kind(kind).is_none() {
                return Err(RegistryError::UnknownKind(kind.clone()));
            }
            if self.builder.delete_by_kind.contains_key(kind) {
                return Err(RegistryError::Duplicate {
                    what: "delete rule",
                    id: kind.to_string(),
                });
            }
        }
        let position = self.builder.delete_rules.len();
        for kind in &rule.kinds {
            self.builder.delete_by_kind.insert(kind.clone(), position);
        }
        self.builder.delete_rules.push(rule);
        Ok(())
    }

    /// Registers a rule that runs inside every command edit, after the command's own changes, in
    /// registration order. Its changes join the command's undo step; an error from it rolls the
    /// whole edit back.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{Mod, Registrar, Registry, RegistryError};
    ///
    /// struct Notes;
    ///
    /// impl Mod for Notes {
    ///     fn namespace(&self) -> &str {
    ///         "notes"
    ///     }
    ///
    ///     fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
    ///         registrar.after_edit(Arc::new(|_transaction| Ok(())));
    ///         Ok(())
    ///     }
    /// }
    ///
    /// let registry = Registry::from_mods([&Notes as &dyn Mod]).unwrap();
    /// assert_eq!(registry.after_edit_rules().count(), 1);
    /// ```
    pub fn after_edit(&mut self, rule: AfterEditFn) {
        self.builder.after_edit_rules.0.push(rule);
    }
}

/// Everything the loaded mods contribute. It never changes after it is built.
///
/// Every iterator follows registration order.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::{CommandDef, CommandId, Mod, Registrar, Registry, RegistryError};
///
/// struct Notes;
///
/// impl Mod for Notes {
///     fn namespace(&self) -> &str {
///         "notes"
///     }
///
///     fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
///         let clear = CommandId::parse("notes.clear").unwrap();
///         registrar.command(CommandDef::new(clear, "Clear notes", |_, _| Ok(())))
///     }
/// }
///
/// let registry = Registry::from_mods([&Notes as &dyn Mod]).unwrap();
/// let labels: Vec<&str> = registry.commands().map(|command| command.label.as_str()).collect();
/// assert_eq!(labels, ["Clear notes"]);
/// ```
#[derive(Debug)]
pub struct Registry {
    /// The sections and kinds of every mod.
    catalog: Arc<Catalog>,
    /// The namespaces of the mods, in the order added.
    namespaces: Vec<Namespace>,
    /// The commands.
    commands: Table<CommandId, CommandDef>,
    /// The tools.
    tools: Table<ToolId, ToolDef>,
    /// The panels.
    panels: Table<PanelId, PanelDef>,
    /// The file formats.
    formats: Table<FormatId, FormatDef>,
    /// The messages, among them one per command.
    messages: Table<QualifiedName, MessageDef>,
    /// The delete rules, in registration order.
    delete_rules: Vec<DeleteRule>,
    /// The position in `delete_rules` of the rule of each kind.
    delete_by_kind: BTreeMap<KindId, usize>,
    /// The after-edit rules, in registration order.
    after_edit_rules: AfterEditRules,
}

impl Registry {
    /// The registry of `mods`, registered in the order given.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Mod, Registry};
    ///
    /// let none: [&dyn Mod; 0] = [];
    /// assert_eq!(Registry::from_mods(none).unwrap().namespaces().count(), 0);
    /// ```
    pub fn from_mods<'a>(
        mods: impl IntoIterator<Item = &'a dyn Mod>,
    ) -> Result<Registry, RegistryError> {
        let mut builder = RegistryBuilder::new();
        for a_mod in mods {
            builder.add(a_mod)?;
        }
        builder.build()
    }

    /// The sections and kinds of every mod.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::RegistryBuilder;
    ///
    /// let registry = RegistryBuilder::new().build().unwrap();
    /// assert_eq!(registry.catalog().sections().count(), 0);
    /// ```
    pub fn catalog(&self) -> &Arc<Catalog> {
        &self.catalog
    }

    /// The namespaces of the mods, in the order added.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::RegistryBuilder;
    ///
    /// assert_eq!(RegistryBuilder::new().build().unwrap().namespaces().count(), 0);
    /// ```
    pub fn namespaces(&self) -> impl Iterator<Item = &Namespace> {
        self.namespaces.iter()
    }

    /// The command with the id `id`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandId, RegistryBuilder};
    ///
    /// let registry = RegistryBuilder::new().build().unwrap();
    /// assert!(registry.command(&CommandId::parse("notes.clear").unwrap()).is_none());
    /// ```
    pub fn command(&self, id: &CommandId) -> Option<&CommandDef> {
        self.commands.get(id)
    }

    /// Every command, in registration order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::RegistryBuilder;
    ///
    /// assert_eq!(RegistryBuilder::new().build().unwrap().commands().count(), 0);
    /// ```
    pub fn commands(&self) -> impl Iterator<Item = &CommandDef> {
        self.commands.iter()
    }

    /// The tool with the id `id`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{RegistryBuilder, ToolId};
    ///
    /// let registry = RegistryBuilder::new().build().unwrap();
    /// assert!(registry.tool(&ToolId::parse("marks.stamp").unwrap()).is_none());
    /// ```
    pub fn tool(&self, id: &ToolId) -> Option<&ToolDef> {
        self.tools.get(id)
    }

    /// Every tool, in registration order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::RegistryBuilder;
    ///
    /// assert_eq!(RegistryBuilder::new().build().unwrap().tools().count(), 0);
    /// ```
    pub fn tools(&self) -> impl Iterator<Item = &ToolDef> {
        self.tools.iter()
    }

    /// The panel with the id `id`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{PanelId, RegistryBuilder};
    ///
    /// let registry = RegistryBuilder::new().build().unwrap();
    /// assert!(registry.panel(&PanelId::parse("notes.list").unwrap()).is_none());
    /// ```
    pub fn panel(&self, id: &PanelId) -> Option<&PanelDef> {
        self.panels.get(id)
    }

    /// Every panel, in registration order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::RegistryBuilder;
    ///
    /// assert_eq!(RegistryBuilder::new().build().unwrap().panels().count(), 0);
    /// ```
    pub fn panels(&self) -> impl Iterator<Item = &PanelDef> {
        self.panels.iter()
    }

    /// The file format with the id `id`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{FormatId, RegistryBuilder};
    ///
    /// let registry = RegistryBuilder::new().build().unwrap();
    /// assert!(registry.format(&FormatId::parse("notes.archive").unwrap()).is_none());
    /// ```
    pub fn format(&self, id: &FormatId) -> Option<&FormatDef> {
        self.formats.get(id)
    }

    /// Every file format, in registration order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::RegistryBuilder;
    ///
    /// assert_eq!(RegistryBuilder::new().build().unwrap().formats().count(), 0);
    /// ```
    pub fn formats(&self) -> impl Iterator<Item = &FormatDef> {
        self.formats.iter()
    }

    /// The first registered format that lists the extension of `path`, letter case ignored, and
    /// can be read or written as `direction` asks. `None` for a path with no extension.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use seamwright_cmd::{FormatDirection, RegistryBuilder};
    ///
    /// let registry = RegistryBuilder::new().build().unwrap();
    /// assert!(registry.format_for_path(Path::new("coat.notes"), FormatDirection::Read).is_none());
    /// ```
    pub fn format_for_path(&self, path: &Path, direction: FormatDirection) -> Option<&FormatDef> {
        let extension = path.extension()?.to_str()?.to_lowercase();
        self.formats
            .iter()
            .find(|format| format.handles(&extension, direction))
    }

    /// The delete rule that serves the kind `kind`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::RegistryBuilder;
    /// use seamwright_doc::KindId;
    ///
    /// let registry = RegistryBuilder::new().build().unwrap();
    /// assert!(registry.delete_rule(&KindId::parse("notes.note").unwrap()).is_none());
    /// ```
    pub fn delete_rule(&self, kind: &KindId) -> Option<&DeleteRule> {
        self.delete_rules.get(*self.delete_by_kind.get(kind)?)
    }

    /// Every delete rule, in registration order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::RegistryBuilder;
    ///
    /// assert_eq!(RegistryBuilder::new().build().unwrap().delete_rules().count(), 0);
    /// ```
    pub fn delete_rules(&self) -> impl Iterator<Item = &DeleteRule> {
        self.delete_rules.iter()
    }

    /// Every after-edit rule, in registration order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::RegistryBuilder;
    ///
    /// assert_eq!(RegistryBuilder::new().build().unwrap().after_edit_rules().count(), 0);
    /// ```
    pub fn after_edit_rules(&self) -> impl Iterator<Item = &AfterEditFn> {
        self.after_edit_rules.0.iter()
    }

    /// The English text registered for the message key `key`. Every command id is a message
    /// key whose text is the command's label.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::RegistryBuilder;
    /// use seamwright_doc::QualifiedName;
    ///
    /// let registry = RegistryBuilder::new().build().unwrap();
    /// assert!(registry.message(&QualifiedName::parse("notes.refused").unwrap()).is_none());
    /// ```
    pub fn message(&self, key: &QualifiedName) -> Option<&MessageDef> {
        self.messages.get(key)
    }

    /// Every message, in registration order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::RegistryBuilder;
    ///
    /// assert_eq!(RegistryBuilder::new().build().unwrap().messages().count(), 0);
    /// ```
    pub fn messages(&self) -> impl Iterator<Item = &MessageDef> {
        self.messages.iter()
    }
}
