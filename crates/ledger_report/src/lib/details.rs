use log::debug;

#[derive(Debug)]
pub enum IdType {
    EntryKey,
    EntryId,
    CompoundId,
}

pub fn details(id: &str, id_type: IdType) {
    debug!("Get details for entry: [{id}] ({:?})", id_type);
}
