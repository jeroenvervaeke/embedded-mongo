use serde::{Deserialize, Serialize};

pub const CITIES: usize = 20;

/// The one record shape both engines store: a primary key plus five ordinary fields.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Person {
    #[serde(rename = "_id")]
    pub id: i64,
    pub name: String,
    pub age: i64,
    pub city: String,
    pub score: f64,
    pub active: bool,
}

/// Deterministic, so every engine and every run stores identical data.
pub fn people(range: std::ops::Range<i64>) -> Vec<Person> {
    range.map(person).collect()
}

fn person(id: i64) -> Person {
    Person {
        id,
        name: format!("person-{id}"),
        age: 18 + id % 60,
        city: city(id % CITIES as i64),
        score: (id * 37 % 1000) as f64 / 10.0,
        active: id % 3 != 0,
    }
}

pub fn city(index: i64) -> String {
    format!("city-{index}")
}
