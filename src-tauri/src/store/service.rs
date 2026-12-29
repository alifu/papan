//! `Store`: the plain-Rust API behind the Tauri commands. It ties the registry, the open
//! collections and scratch together and keeps each collection's fingerprint (plan §5).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::collection::Collection;
use super::fsio;
use super::history::{History, HistoryRecord, Sent};
use super::lock::{StoreGuard, StoreLock};
use super::registry::{Registry, RegistryEntry};
use super::scratch::Scratch;
use super::secrets::SessionSecrets;
use super::trust::ScriptTrust;
use super::types::{CollectionSummary, CollectionTree, RequestKind, ScratchItem, TreeChange};
use crate::engine::http::types::HistoryEntry;
use crate::error::AppError;

#[derive(Debug)]
pub struct Store {
    app_data: PathBuf,
    lock: StoreLock,
    registry: Registry,
    /// The registry entries the app has shown; anything else is news to it.
    listed: Vec<RegistryEntry>,
    pub(super) scratch: Scratch,
    fingerprints: HashMap<String, u64>,
    pub(super) secrets: SessionSecrets,
    history: History,
    trust: ScriptTrust,
}

fn summary(
    entry: &RegistryEntry,
    collection: Option<&Collection>,
    scripts_trusted: bool,
    add_only: bool,
) -> CollectionSummary {
    let fallback = || {
        entry
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    CollectionSummary {
        id: entry.id.clone(),
        name: collection.map_or_else(fallback, |c| c.name.clone()),
        path: entry.path.display().to_string(),
        available: collection.is_some(),
        scripts_trusted,
        add_only,
    }
}

/// Opens a registered collection only while its folder still canonicalises to the stored
/// (canonical) path, so a folder swapped for a symlink becomes unavailable.
fn open_registered(entry: &RegistryEntry) -> Result<Collection, AppError> {
    let canonical = fsio::canonicalize(&entry.path)?;
    if canonical != entry.path {
        return Err(
            AppError::invalid_input("The collection folder has moved or is now a link.")
                .with_detail(entry.path.display().to_string()),
        );
    }
    Collection::open(&canonical)
}

impl Store {
    /// A store over `app_data` (created if missing). Tests pass a temp dir.
    pub fn new(app_data: &Path) -> Result<Self, AppError> {
        fsio::create_dir_all(app_data)?;
        Ok(Self::load(app_data, Scratch::new(app_data)?))
    }

    /// A store for reading only: nothing is created, and `app_data` must already exist.
    pub fn open_existing(app_data: &Path) -> Result<Self, AppError> {
        if !app_data.is_dir() {
            return Err(AppError::not_found(format!(
                "Papan has no data at {}. Open the app once, or check PAPAN_APP_DATA.",
                app_data.display()
            )));
        }
        Ok(Self::load(app_data, Scratch::at(app_data)))
    }

    fn load(app_data: &Path, scratch: Scratch) -> Self {
        Self {
            app_data: app_data.to_path_buf(),
            lock: StoreLock::new(app_data),
            registry: Registry::load(app_data),
            listed: Vec::new(),
            scratch,
            fingerprints: HashMap::new(),
            secrets: SessionSecrets::default(),
            history: History::new(app_data),
            trust: ScriptTrust::load(app_data),
        }
    }

    pub fn app_data(&self) -> &Path {
        &self.app_data
    }

    /// Keeps other Papan processes from changing anything until the guard is dropped. May
    /// be nested. Take it before reading what the change is based on.
    pub fn exclusive(&self) -> Result<Arc<StoreGuard>, AppError> {
        self.lock.acquire()
    }

    fn entry(&self, id: &str) -> Result<RegistryEntry, AppError> {
        self.registry.find(id).cloned()
    }

    pub fn scripts_trusted(&self, collection_id: &str) -> bool {
        self.trust.is_trusted(collection_id)
    }

    pub fn set_scripts_trusted(
        &mut self,
        collection_id: &str,
        trusted: bool,
    ) -> Result<(), AppError> {
        let _exclusive = self.exclusive()?;
        self.entry(collection_id)?;
        if trusted {
            self.trust.trust(collection_id)
        } else {
            self.trust.distrust(collection_id)
        }
    }

    /// Folder of an open collection, for Git (plan 10).
    pub fn collection_root(&self, id: &str) -> Result<PathBuf, AppError> {
        Ok(self.entry(id)?.path)
    }

    pub(super) fn open_entry(&self, id: &str) -> Result<(RegistryEntry, Collection), AppError> {
        let entry = self.entry(id)?;
        let collection = open_registered(&entry)?;
        Ok((entry, collection))
    }

    pub(super) fn remember(&mut self, id: &str, collection: &Collection) {
        self.fingerprints
            .insert(id.to_string(), collection.fingerprint());
    }

    /// True unless an outside change is still waiting to be reported. Then a write must
    /// not `remember`, or the watcher would never report it.
    pub(super) fn is_settled(&self, id: &str, collection: &Collection) -> bool {
        self.fingerprints
            .get(id)
            .is_none_or(|known| *known == collection.fingerprint())
    }

    /// Ids of every open collection, available or not.
    pub fn collection_ids(&self) -> Vec<String> {
        let entries = self.registry.entries();
        entries.iter().map(|entry| entry.id.clone()).collect()
    }

    /// Every open collection; a folder that cannot be opened is `available: false`.
    /// Includes what another process opened or closed since.
    pub fn list_collections(&mut self) -> Vec<CollectionTree> {
        for result in [self.registry.reload(), self.trust.reload()] {
            if let Err(error) = result {
                tracing::warn!(detail = ?error.detail, "{error} Keeping the loaded list.");
            }
        }
        let entries = self.registry.entries().to_vec();
        self.listed.clone_from(&entries);
        entries
            .iter()
            .map(|entry| {
                let collection = open_registered(entry)
                    .map_err(|error| tracing::warn!(id = %entry.id, "{error}"))
                    .ok();
                if let Some(collection) = &collection {
                    if !self.fingerprints.contains_key(&entry.id) {
                        collection.sweep_temp_files();
                        self.remember(&entry.id, collection);
                    }
                }
                self.tree_of(entry, collection.as_ref())
            })
            .collect()
    }

    /// True when another process opened or closed a collection since the app last listed
    /// them. Reported once.
    pub fn refresh_registry(&mut self) -> bool {
        if let Err(error) = self.registry.reload() {
            tracing::warn!(detail = ?error.detail, "{error} Keeping the loaded list.");
            return false;
        }
        let changed = self.registry.entries() != self.listed.as_slice();
        self.listed = self.registry.entries().to_vec();
        changed
    }

    /// Ids and roots of the collections that can be watched right now.
    pub fn watch_targets(&self) -> Vec<(String, PathBuf)> {
        self.registry
            .entries()
            .iter()
            .filter(|entry| open_registered(entry).is_ok())
            .map(|entry| (entry.id.clone(), entry.path.clone()))
            .collect()
    }

    pub fn create_collection(
        &mut self,
        parent: &Path,
        name: &str,
    ) -> Result<CollectionTree, AppError> {
        let _exclusive = self.exclusive()?;
        let collection = Collection::create(parent, name)?;
        let root = collection.root.clone();
        self.register(collection).inspect_err(|_| {
            // Only the folder made just now: `create` never takes over an existing one.
            if let Err(error) = fsio::remove_dir_all(&root) {
                tracing::warn!(detail = ?error.detail, "could not remove a new collection");
            }
        })
    }

    /// Opens the folder at `path`; an already open folder returns its existing entry.
    pub fn open_collection(&mut self, path: &Path) -> Result<CollectionTree, AppError> {
        let canonical = fsio::canonicalize(path)?;
        let collection = Collection::open(&canonical)?;
        self.register(collection)
    }

    /// Opens a folder that came from outside (a Git clone): its scripts do not run until
    /// the user trusts them. Not left open when that cannot be recorded.
    pub fn open_untrusted(&mut self, path: &Path) -> Result<CollectionTree, AppError> {
        let _exclusive = self.exclusive()?;
        let id = self.open_collection(path)?.collection.id;
        if let Err(error) = self.set_scripts_trusted(&id, false) {
            self.close_collection(&id)?;
            return Err(error);
        }
        self.read_tree(&id)
    }

    fn register(&mut self, collection: Collection) -> Result<CollectionTree, AppError> {
        let _exclusive = self.exclusive()?;
        let root = fsio::canonicalize(&collection.root)?;
        let entry = self.registry.add(&root)?;
        collection.sweep_temp_files();
        self.remember(&entry.id, &collection);
        if !self.listed.contains(&entry) {
            self.listed.push(entry.clone());
        }
        Ok(self.tree_of(&entry, Some(&collection)))
    }

    fn tree_of(&self, entry: &RegistryEntry, collection: Option<&Collection>) -> CollectionTree {
        let trusted = self.trust.is_trusted(&entry.id);
        let add_only = self.is_add_only(&entry.id);
        CollectionTree {
            collection: summary(entry, collection, trusted, add_only),
            children: collection.map(Collection::tree).unwrap_or_default(),
        }
    }

    /// Forgets the collection; its files are untouched.
    pub fn close_collection(&mut self, id: &str) -> Result<(), AppError> {
        let _exclusive = self.exclusive()?;
        self.registry.remove(id)?;
        self.listed.retain(|entry| entry.id != id);
        self.fingerprints.remove(id);
        Ok(())
    }

    pub fn read_tree(&self, id: &str) -> Result<CollectionTree, AppError> {
        let entry = self.entry(id)?;
        let collection = open_registered(&entry).ok();
        Ok(self.tree_of(&entry, collection.as_ref()))
    }

    /// Runs one tree operation, then refreshes the fingerprint and returns the new tree.
    pub(super) fn mutate(
        &mut self,
        id: &str,
        operation: impl FnOnce(&Collection) -> Result<Option<String>, AppError>,
    ) -> Result<TreeChange, AppError> {
        let _exclusive = self.exclusive()?;
        let (entry, collection) = self.open_entry(id)?;
        let settled = self.is_settled(id, &collection);
        let result = self.keeping_secrets(Some(id), |_| operation(&collection));
        if settled {
            self.remember(id, &collection);
        }
        let path = result?;
        Ok(TreeChange {
            tree: self.tree_of(&entry, Some(&collection)),
            path,
        })
    }

    pub fn create_folder(
        &mut self,
        id: &str,
        parent: &str,
        name: &str,
    ) -> Result<TreeChange, AppError> {
        self.mutate(id, |c| c.create_folder(parent, name).map(Some))
    }

    pub fn create_request(
        &mut self,
        id: &str,
        parent: &str,
        name: &str,
        kind: RequestKind,
    ) -> Result<TreeChange, AppError> {
        self.mutate(id, |c| c.create_request(parent, name, kind).map(Some))
    }

    pub fn rename_node(
        &mut self,
        id: &str,
        path: &str,
        name: &str,
    ) -> Result<TreeChange, AppError> {
        self.mutate(id, |c| c.rename(path, name).map(Some))
    }

    pub fn delete_node(&mut self, id: &str, path: &str) -> Result<TreeChange, AppError> {
        self.mutate(id, |c| c.delete(path).map(|()| None))
    }

    pub fn move_node(
        &mut self,
        id: &str,
        path: &str,
        target_folder: &str,
        index: u32,
    ) -> Result<TreeChange, AppError> {
        self.mutate(id, |c| c.move_node(path, target_folder, index).map(Some))
    }

    pub fn append_history(&self, sent: &Sent<'_>) -> Result<(), AppError> {
        self.history.append(HistoryRecord::new(sent))
    }

    pub fn list_history(&self) -> Vec<HistoryEntry> {
        self.history.list()
    }

    pub fn clear_history(&self) -> Result<(), AppError> {
        self.history.clear()
    }

    /// A new scratch request from a history snapshot; collections are never touched.
    pub fn restore_history_entry(&self, id: &str) -> Result<ScratchItem, AppError> {
        let record = self.history.find(id)?;
        self.scratch
            .create_from(&record.entry.name, &record.content)
    }

    /// Recomputes the fingerprint; true when it differs from the stored one (an outside change).
    pub fn refresh_fingerprint(&mut self, id: &str) -> bool {
        let Ok((_, collection)) = self.open_entry(id) else {
            return self.fingerprints.remove(id).is_some();
        };
        let current = collection.fingerprint();
        self.fingerprints.insert(id.to_string(), current) != Some(current)
    }
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;
