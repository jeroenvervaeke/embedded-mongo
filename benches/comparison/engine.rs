use crate::{
    mongo::Mongo,
    sqlite::{Durability, Sqlite},
    store::Store,
};
use anyhow::Result;
use std::path::Path;
use tempfile::TempDir;

/// An engine under test, before it has been opened.
#[derive(Clone, Copy)]
pub enum Engine {
    Mongo,
    Sqlite(Durability),
}

/// An engine that is open on a directory of its own, which lives as long as this does.
pub struct Open {
    pub engine: Engine,
    pub store: Box<dyn Store>,
    pub _directory: TempDir,
}

impl Engine {
    pub const ALL: [Engine; 3] = [
        Engine::Mongo,
        Engine::Sqlite(Durability::Default),
        Engine::Sqlite(Durability::Wal),
    ];

    pub fn label(self) -> &'static str {
        match self {
            Engine::Mongo => "embedded-mongodb",
            Engine::Sqlite(Durability::Default) => "sqlite (default)",
            Engine::Sqlite(Durability::Wal) => "sqlite (wal)",
        }
    }

    /// The process may hold only one embedded-mongodb client at a time, so close a store
    /// before opening the next one of the same engine.
    pub fn open(self, directory: &Path) -> Result<Box<dyn Store>> {
        Ok(match self {
            Engine::Mongo => Box::new(Mongo::open(directory)?),
            Engine::Sqlite(durability) => Box::new(Sqlite::open(directory, durability)?),
        })
    }

    pub fn open_in_new_directory(self) -> Result<Open> {
        let directory = tempfile::tempdir()?;
        let store = self.open(directory.path())?;
        Ok(Open {
            engine: self,
            store,
            _directory: directory,
        })
    }
}
