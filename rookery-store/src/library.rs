use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::backup::set_thumbnails_aside;
use crate::colors::perceptual;
use crate::connection::{
    TIMEOUT, UseLock, create_if_missing, database_path, is_damaged, lock_opening, mark_in_use,
    mark_in_use_in_turn, now, prepare_thumbnails, report_if_in_use, thumbnails_header_damaged,
    use_exclusively_in_turn,
};
use crate::database::{DatabaseState, require_database};
use crate::duplicates::write_signature;
use crate::history::Record;
use crate::open_database::OpenDatabase;
use crate::organize::{clean_name, require};
use crate::prepare::{PreparedFile, pack_color, prepare, prepare_without_writing};
use crate::reader::{ChangeKind, Reader, library_id, original_path_of};
use crate::source::Source;
use crate::watcher::ring;
use crate::{
    Author, Channel, Condition, Effect, Error, FileKind, Fingerprint, ItemId, LibraryId,
    OperationKind, journal, migration, original, session,
};

const ONE_DAY: i64 = 24 * 60 * 60 * 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    New(ItemId),
    Duplicate(ItemId),
}

impl Added {
    pub const fn item(self) -> ItemId {
        match self {
            Self::New(item) | Self::Duplicate(item) => item,
        }
    }
}

pub struct Library {
    pub(crate) connection: OpenDatabase,
    pub(crate) folder: PathBuf,
    pub(crate) author: Author,
    pub(crate) effect: Effect,
    id: LibraryId,
    use_lock: UseLock,
}

impl Library {
    pub fn open(folder: impl Into<PathBuf>, author: Author) -> Result<Self, Error> {
        let folder = folder.into();
        require_database(&folder)?;
        let if_stale = if author.channel == Channel::Maintenance {
            IfStale::Refuse
        } else {
            IfStale::Update
        };
        Self::enter(folder, author, if_stale)
    }

    pub fn open_or_create(folder: impl Into<PathBuf>, author: Author) -> Result<Self, Error> {
        let folder = folder.into();
        fs::create_dir_all(&folder).map_err(Error::file(&folder))?;
        let has_others = has_other_files(&folder)?;
        match DatabaseState::inspect(&folder, TIMEOUT)? {
            DatabaseState::Absent if has_others => {
                return Err(Error::FolderNotEmpty { path: folder });
            }
            DatabaseState::Absent => create_if_missing(&database_path(&folder))?,
            _ => require_database(&folder)?,
        }
        Self::enter(folder, author, IfStale::Update)
    }

    fn enter(folder: PathBuf, author: Author, if_stale: IfStale) -> Result<Self, Error> {
        let _one_app_at_a_time = lock_opening(&folder)?;
        if thumbnails_header_damaged(&folder)? && use_exclusively_in_turn(&folder).is_ok() {
            set_thumbnails_aside(&folder)?;
        }
        let use_lock = mark_in_use_in_turn(&folder)?;
        Self::prepare_folder(folder, author, use_lock, if_stale).map_err(report_if_in_use)
    }

    pub(crate) fn prepare_folder(
        folder: PathBuf,
        author: Author,
        use_lock: UseLock,
        if_stale: IfStale,
    ) -> Result<Self, Error> {
        let (connection, id) = OpenDatabase::open(&folder, |connection| {
            match if_stale {
                IfStale::Update => migration::update(connection, &folder)?,
                IfStale::Refuse => {
                    migration::require_current_format(connection)?;
                }
            }
            prepare_thumbnails(connection)?;
            record_visit(connection, &author)?;
            library_id(connection)
        })?;
        Ok(Self {
            connection,
            folder,
            author,
            effect: Effect::default(),
            id,
            use_lock,
        })
    }

    pub const fn id(&self) -> LibraryId {
        self.id
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn reader(&self) -> Result<Reader, Error> {
        self.connection.require_unmoved()?;
        Reader::with_use_lock(&self.folder, self.use_lock.clone())
    }

    pub fn prepare(folder: &Path, source: &Path) -> Result<PreparedFile, Error> {
        Self::prepare_source(folder, Source::File(source))
    }

    pub fn prepare_bytes(folder: &Path, name: &str, content: &[u8]) -> Result<PreparedFile, Error> {
        let name = &clean_name(name)?;
        Self::prepare_source(folder, Source::Bytes { name, content })
    }

    fn prepare_source(folder: &Path, source: Source<'_>) -> Result<PreparedFile, Error> {
        let _use_lock = mark_in_use(folder)?;
        if !database_path(folder).is_file() {
            require_database(folder)?;
        }
        if journal::is_foreign(folder) {
            return Err(Error::ReplacedDatabase {
                path: database_path(folder),
            });
        }
        session::require_in_place(folder)?;
        prepare(folder, source)
    }

    pub fn add(&mut self, source: &Path) -> Result<Added, Error> {
        self.add_source(Source::File(source))
    }

    pub fn add_bytes(&mut self, name: &str, content: &[u8]) -> Result<Added, Error> {
        let name = &clean_name(name)?;
        self.add_source(Source::Bytes { name, content })
    }

    fn add_source(&mut self, source: Source<'_>) -> Result<Added, Error> {
        self.connection.require_unmoved()?;
        migration::check(&self.connection)?;
        let added_items = match self.effect {
            Effect::DryRun => self.add_prepared([&prepare_without_writing(source)?]),
            Effect::Apply => {
                let attempt = self.add_prepared([&prepare(&self.folder, source)?]);
                if matches!(attempt, Err(Error::MissingOriginal)) {
                    self.add_prepared([&prepare(&self.folder, source)?])
                } else {
                    attempt
                }
            }
        };
        added_items?.pop().ok_or(Error::ItemNotFound)
    }

    pub fn add_prepared<'a>(
        &mut self,
        prepared_files: impl IntoIterator<Item = &'a PreparedFile>,
    ) -> Result<Vec<Added>, Error> {
        let (folder, app) = (self.folder.clone(), self.author.app.clone());
        let prepared_files: Vec<&PreparedFile> = prepared_files.into_iter().collect();
        self.write_thumbnails(&prepared_files)?;
        self.run_operation(OperationKind::Add, |record| {
            prepared_files
                .into_iter()
                .map(|prepared| {
                    let content = register_content(record, &folder, prepared)?;
                    register_item(record, prepared, &app).map(|item| match content {
                        ContentStatus::New => Added::New(item),
                        ContentStatus::Duplicate => Added::Duplicate(item),
                    })
                })
                .collect()
        })
    }

    pub fn move_to_trash(&mut self, items: &[ItemId]) -> Result<(), Error> {
        self.run_operation(OperationKind::MoveToTrash, |record| {
            let mut swap = record.transaction.prepare_cached(
                "UPDATE item SET trashed_at = ?2 WHERE id = ?1 AND trashed_at IS NULL",
            )?;
            for item in items {
                require(swap.execute(params![item, record.now])?)?;
                record.log_change(*item, ChangeKind::Trashed)?;
            }
            Ok(())
        })
    }

    pub fn restore_from_trash(&mut self, items: &[ItemId]) -> Result<(), Error> {
        self.run_operation(OperationKind::RestoreFromTrash, |record| {
            let mut swap = record.transaction.prepare_cached(
                "UPDATE item SET trashed_at = NULL WHERE id = ?1 AND trashed_at IS NOT NULL",
            )?;
            for item in items {
                require(swap.execute([item])?)?;
                record.log_change(*item, ChangeKind::Restored)?;
            }
            Ok(())
        })
    }

    pub fn original_path(&self, item: ItemId) -> Result<PathBuf, Error> {
        original_path_of(&self.connection, &self.folder, item)
    }

    pub(crate) fn write_thumbnails(
        &mut self,
        prepared_files: &[&PreparedFile],
    ) -> Result<(), Error> {
        if self.effect == Effect::DryRun {
            return Ok(());
        }
        let ready = prepared_files.iter().filter_map(|prepared| {
            let image = prepared.preview.thumbnail()?;
            Some((prepared.fingerprint, image))
        });
        self.edit_thumbnails(|transaction| {
            let mut insert = transaction.prepare_cached(
                "INSERT OR IGNORE INTO thumbnails.thumbnail (fingerprint, data) VALUES (?1, ?2)",
            )?;
            for (fingerprint, image) in ready {
                insert.execute(params![fingerprint, image.data])?;
                write_signature(transaction, fingerprint, &image.signature)?;
            }
            Ok(())
        })
    }

    pub(crate) fn edit_thumbnails(
        &mut self,
        edit: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<()>,
    ) -> Result<(), Error> {
        let transaction = self.connection.begin()?;
        let edited = edit(&transaction)
            .map_err(Error::from)
            .and_then(|()| transaction.commit());
        match edited {
            Err(Error::Database(cause)) if is_damaged(&cause) => Ok(()),
            other => other,
        }
    }

    pub(crate) fn notify(&self) {
        if self.effect == Effect::Apply {
            ring(self.id);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum IfStale {
    Update,
    Refuse,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ContentStatus {
    New,
    Duplicate,
}

pub(crate) fn register_content(
    record: &Record<'_>,
    folder: &Path,
    prepared: &PreparedFile,
) -> Result<ContentStatus, Error> {
    let image = prepared.preview.thumbnail();
    let (width, height, color) =
        image.map_or((0, 0, 0), |image| (image.width, image.height, image.color));
    let rows = record
        .transaction
        .prepare_cached(
            "INSERT OR IGNORE INTO content
                 (fingerprint, extension, bytes, width, height, color, kind, condition)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )?
        .execute(params![
            prepared.fingerprint,
            prepared.extension,
            prepared.bytes,
            width,
            height,
            color,
            prepared.kind().code(),
            prepared.preview.condition().code(),
        ])?;
    record
        .transaction
        .prepare_cached("DELETE FROM to_delete WHERE fingerprint = ?1")?
        .execute([prepared.fingerprint])?;
    if prepared.in_library {
        check_presence(record, folder, prepared)?;
    }
    write_colors(record.transaction, prepared)?;
    if rows == 0 {
        recognize(record, prepared)?;
        Ok(ContentStatus::Duplicate)
    } else {
        Ok(ContentStatus::New)
    }
}

fn recognize(record: &Record<'_>, prepared: &PreparedFile) -> Result<(), Error> {
    let (kind, condition) = record
        .transaction
        .prepare_cached("SELECT kind, condition FROM content WHERE fingerprint = ?1")?
        .query_row([prepared.fingerprint], |row| {
            Ok((
                FileKind::from_code(row.get(0)?),
                Condition::from_code(row.get(1)?),
            ))
        })?;
    if kind == FileKind::Other && prepared.kind() != FileKind::Other {
        record.transaction.execute(
            "UPDATE content SET kind = ?2 WHERE fingerprint = ?1",
            params![prepared.fingerprint, prepared.kind().code()],
        )?;
    }
    if prepared.in_library && matches!(condition, Condition::Missing | Condition::Altered) {
        mark_as_put_back(record, prepared)?;
    }
    Ok(())
}

pub(crate) fn mark_as_put_back(record: &Record<'_>, prepared: &PreparedFile) -> Result<(), Error> {
    record.transaction.execute(
        "UPDATE content SET condition = ?2 WHERE fingerprint = ?1",
        params![prepared.fingerprint, prepared.preview.condition().code()],
    )?;
    write_colors(record.transaction, prepared)?;
    notify_owners(record, prepared.fingerprint, ChangeKind::Replaced)
}

pub(crate) fn notify_owners(
    record: &Record<'_>,
    fingerprint: Fingerprint,
    change_kind: ChangeKind,
) -> Result<(), Error> {
    let owners: Vec<ItemId> = record
        .transaction
        .prepare_cached("SELECT id FROM item WHERE fingerprint = ?1")?
        .query_map([fingerprint], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    owners
        .into_iter()
        .try_for_each(|item| record.log_change(item, change_kind))
}

pub(crate) fn write_colors(connection: &Connection, prepared: &PreparedFile) -> Result<(), Error> {
    let Some(image) = prepared.preview.thumbnail() else {
        return Ok(());
    };
    let mut insert = connection.prepare_cached(
        "INSERT OR IGNORE INTO color
             (fingerprint, position, color, share, lightness, green_red, blue_yellow)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    for (position, tone) in image.tones.iter().enumerate() {
        let [lightness, green_red, blue_yellow] = perceptual(tone.color);
        insert.execute(params![
            prepared.fingerprint,
            position,
            pack_color(tone.color),
            tone.share,
            lightness,
            green_red,
            blue_yellow,
        ])?;
    }
    Ok(())
}

fn check_presence(
    record: &Record<'_>,
    folder: &Path,
    prepared: &PreparedFile,
) -> Result<(), Error> {
    let extension: String = record
        .transaction
        .prepare_cached("SELECT extension FROM content WHERE fingerprint = ?1")?
        .query_row([prepared.fingerprint], |row| row.get(0))?;
    let registered = original::path(folder, prepared.fingerprint, &extension);
    let present = original::path(folder, prepared.fingerprint, &prepared.extension);
    if extension == prepared.extension || !present.is_file() {
        return if registered.is_file() {
            Ok(())
        } else {
            Err(Error::MissingOriginal)
        };
    }
    if !original::is_intact(&registered, prepared.fingerprint, prepared.bytes) {
        record.transaction.execute(
            "UPDATE content SET extension = ?2 WHERE fingerprint = ?1",
            params![prepared.fingerprint, prepared.extension],
        )?;
    }
    Ok(())
}

fn register_item(record: &Record<'_>, prepared: &PreparedFile, app: &str) -> Result<ItemId, Error> {
    let item = ItemId::new();
    record
        .transaction
        .prepare_cached(
            "INSERT INTO item (id, fingerprint, name, origin, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?
        .execute(params![
            item,
            prepared.fingerprint,
            prepared.name,
            app,
            record.now
        ])?;
    record.rebuild_search_text(item)?;
    record.log_change(item, ChangeKind::Added)?;
    Ok(item)
}

fn record_visit(connection: &Connection, author: &Author) -> Result<(), Error> {
    let now = now();
    let previous: Option<(u32, i64)> = connection
        .query_row(
            "SELECT format, seen_at FROM app WHERE name = ?1",
            [&author.app],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let format = migration::known_format();
    if previous.is_some_and(|(before, seen)| before == format && now - seen < ONE_DAY) {
        return Ok(());
    }
    connection.execute(
        "INSERT INTO app (name, format, seen_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (name) DO UPDATE SET format = excluded.format, seen_at = excluded.seen_at",
        params![author.app, format, now],
    )?;
    Ok(())
}

fn has_other_files(folder: &Path) -> Result<bool, Error> {
    let entries = fs::read_dir(folder).map_err(Error::file(folder))?;
    for entry in entries {
        let name = entry.map_err(Error::file(folder))?.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with('.') && !name.ends_with(".lock") {
            return Ok(true);
        }
    }
    Ok(false)
}
