//! Changes of a collection's or folder's own file that leave the folder where it is, so
//! held paths stay valid. Name and scripts are written together, with the store lock held.
//! These are for the MCP tools: a script they add or change needs the user's approval.

use super::collection::{read_folder_file, write_folder_file, COLLECTION_FILE};
use super::paths::FOLDER_FILE;
use super::script_model::validate_scripts;
use super::types::Scripts;
use super::{fsio, model, Store};
use crate::error::AppError;

impl Store {
    /// Sets the stored name, unless `None`, and what `change` makes of the scripts on disk.
    pub fn update_collection_file(
        &mut self,
        id: &str,
        name: Option<&str>,
        change: impl FnOnce(&Scripts) -> Result<Scripts, AppError>,
    ) -> Result<(), AppError> {
        let name = name.map(model::clean_name).transpose()?;
        let approvals = self.approvals();
        self.change(id, |collection| {
            let file = collection.read_collection_file()?;
            let disk = file.scripts(COLLECTION_FILE)?;
            let scripts = change(&disk)?;
            validate_scripts(COLLECTION_FILE, &scripts)?;
            if name.is_none() && scripts == disk {
                return Ok(());
            }
            approvals.require(&disk, &scripts)?;
            let updated = model::CollectionFile {
                name: name.unwrap_or_else(|| file.name.clone()),
                ..file.with_scripts(&scripts)
            };
            let path = collection.root.join(COLLECTION_FILE);
            fsio::write_atomic(&path, updated.to_yaml()?.as_bytes())?;
            Ok(())
        })
    }

    /// Like [`Store::update_collection_file`], for the folder at `rel`.
    pub fn update_folder_file(
        &mut self,
        id: &str,
        rel: &str,
        name: Option<&str>,
        change: impl FnOnce(&Scripts) -> Result<Scripts, AppError>,
    ) -> Result<(), AppError> {
        if rel.is_empty() {
            return Err(AppError::invalid_input(
                "The collection root is not a folder. Update the collection instead.",
            ));
        }
        let name = name.map(model::clean_name).transpose()?;
        let approvals = self.approvals();
        self.change(id, |collection| {
            let dir = collection.dir_at(rel)?;
            let file = read_folder_file(&dir)?;
            let disk = file.scripts(FOLDER_FILE)?;
            let scripts = change(&disk)?;
            validate_scripts(FOLDER_FILE, &scripts)?;
            if name.is_none() && scripts == disk {
                return Ok(());
            }
            approvals.require(&disk, &scripts)?;
            let renamed = name.map(|name| file.with_name(&name)).unwrap_or(file);
            write_folder_file(&dir, &renamed.with_scripts(&scripts))
        })
    }

    /// Adds a folder together with its scripts. Returns its path.
    pub fn create_scripted_folder(
        &mut self,
        id: &str,
        parent: &str,
        name: &str,
        scripts: &Scripts,
    ) -> Result<String, AppError> {
        let approvals = self.approvals();
        self.change(id, |c| {
            approvals.require(&Scripts::default(), scripts)?;
            c.create_scripted_folder(parent, name, scripts)
        })
    }
}
