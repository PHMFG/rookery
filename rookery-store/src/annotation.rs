use rusqlite::types::ToSql;
use rusqlite::{OptionalExtension, params};

use crate::history::Record;
use crate::organize::require;
use crate::reader::ChangeKind;
use crate::text_folding::fold_text;
use crate::{AnnotationId, Error, ItemId, Library, OperationKind, Reader};

const UNITS_PER_SIDE: f32 = 1_000_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Spot {
    x: u32,
    y: u32,
}

impl Spot {
    pub fn new(x: f32, y: f32) -> Option<Self> {
        let inside = |side: f32| {
            (0.0..=1.0)
                .contains(&side)
                .then(|| (side * UNITS_PER_SIDE).round() as u32)
        };
        Some(Self {
            x: inside(x)?,
            y: inside(y)?,
        })
    }

    pub fn x(self) -> f32 {
        self.x as f32 / UNITS_PER_SIDE
    }

    pub fn y(self) -> f32 {
        self.y as f32 / UNITS_PER_SIDE
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Annotation {
    pub id: AnnotationId,
    pub point: Spot,
    pub text: String,
    pub created_at: i64,
}

impl Reader {
    pub fn annotations(&self, item: ItemId) -> Result<Vec<Annotation>, Error> {
        self.list(
            "SELECT anotacao.id, x, y, texto, criada_em
             FROM anotacao JOIN item ON item.ordem = anotacao.item
             WHERE item.id = ?1 ORDER BY criada_em, anotacao.id",
            item,
            |row| {
                Ok(Annotation {
                    id: row.get(0)?,
                    point: Spot {
                        x: row.get(1)?,
                        y: row.get(2)?,
                    },
                    text: row.get(3)?,
                    created_at: row.get(4)?,
                })
            },
        )
    }
}

impl Library {
    pub fn create_annotation(
        &mut self,
        item: ItemId,
        point: Spot,
        text: &str,
    ) -> Result<AnnotationId, Error> {
        let folded = require_text(text)?;
        self.run_operation(OperationKind::CreateAnnotation, |record| {
            let annotation = AnnotationId::new();
            let rows = record
                .transaction
                .prepare_cached(
                    "INSERT INTO anotacao (id, item, x, y, texto, simples, criada_em)
                     SELECT ?2, ordem, ?3, ?4, ?5, ?6, ?7 FROM item WHERE id = ?1",
                )?
                .execute(params![
                    item, annotation, point.x, point.y, text, folded, record.now
                ])?;
            require(rows)?;
            record.log_change(item, ChangeKind::Changed)?;
            Ok(annotation)
        })
    }

    pub fn edit_annotation(&mut self, annotation: AnnotationId, text: &str) -> Result<(), Error> {
        let folded = require_text(text)?;
        self.run_operation(OperationKind::EditAnnotation, |record| {
            edit(
                record,
                annotation,
                "UPDATE anotacao SET texto = ?2, simples = ?3 WHERE id = ?1",
                params![annotation, text, folded],
            )
        })
    }

    pub fn move_annotation(&mut self, annotation: AnnotationId, point: Spot) -> Result<(), Error> {
        self.run_operation(OperationKind::EditAnnotation, |record| {
            edit(
                record,
                annotation,
                "UPDATE anotacao SET x = ?2, y = ?3 WHERE id = ?1",
                params![annotation, point.x, point.y],
            )
        })
    }

    pub fn delete_annotation(&mut self, annotation: AnnotationId) -> Result<(), Error> {
        self.run_operation(OperationKind::DeleteAnnotation, |record| {
            edit(
                record,
                annotation,
                "DELETE FROM anotacao WHERE id = ?1",
                params![annotation],
            )
        })
    }
}

fn require_text(text: &str) -> Result<String, Error> {
    let folded = fold_text(text);
    if folded.trim().is_empty() {
        Err(Error::EmptyAnnotation)
    } else {
        Ok(folded)
    }
}

fn edit(
    record: &Record<'_>,
    annotation: AnnotationId,
    sql: &str,
    values: &[&dyn ToSql],
) -> Result<(), Error> {
    let item: Option<ItemId> = record
        .transaction
        .prepare_cached(
            "SELECT item.id FROM anotacao JOIN item ON item.ordem = anotacao.item
             WHERE anotacao.id = ?1",
        )?
        .query_row([annotation], |row| row.get(0))
        .optional()?;
    let item = item.ok_or(Error::AnnotationNotFound)?;
    record.transaction.prepare_cached(sql)?.execute(values)?;
    record.log_change(item, ChangeKind::Changed)
}

pub(crate) fn copy_annotations(record: &Record<'_>, from: ItemId, to: ItemId) -> Result<(), Error> {
    let mut read = record.transaction.prepare_cached(
        "SELECT anotacao.id FROM anotacao JOIN item ON item.ordem = anotacao.item
         WHERE item.id = ?1 AND NOT EXISTS (
             SELECT 1 FROM anotacao AS igual
             WHERE igual.item = (SELECT ordem FROM item WHERE id = ?2)
               AND igual.x = anotacao.x AND igual.y = anotacao.y
               AND igual.texto = anotacao.texto)
         ORDER BY criada_em, anotacao.id",
    )?;
    let missing: Vec<AnnotationId> = read
        .query_map(params![from, to], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let mut copy = record.transaction.prepare_cached(
        "INSERT INTO anotacao (id, item, x, y, texto, simples, criada_em)
         SELECT ?2, (SELECT ordem FROM item WHERE id = ?3), x, y, texto, simples, criada_em
         FROM anotacao WHERE id = ?1",
    )?;
    for annotation in missing {
        copy.execute(params![annotation, AnnotationId::new(), to])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_outside_the_image_does_not_exist() {
        for (x, y) in [
            (-0.01, 0.5),
            (0.5, 1.01),
            (f32::NAN, 0.5),
            (0.5, f32::INFINITY),
        ] {
            assert_eq!(Spot::new(x, y), None);
        }
        for corner in [(0.0, 0.0), (1.0, 1.0)] {
            let point = Spot::new(corner.0, corner.1).unwrap();
            assert_eq!((point.x(), point.y()), corner);
        }
    }

    #[test]
    fn a_spot_read_and_written_again_does_not_move() {
        for part in 0..=1000_u16 {
            let point = Spot::new(f32::from(part) / 1000.0, 0.3).unwrap();
            assert_eq!(Spot::new(point.x(), point.y()), Some(point));
        }
    }
}
