use crate::person::Person;
use anyhow::Result;

/// The operations measured, with the same meaning for every engine. Mutations answer how many
/// records they touched, so a benchmark can check it did the work it claims.
pub trait Store {
    /// Shuts the engine down cleanly, flushing what it holds to its files.
    fn close(self: Box<Self>) -> Result<()>;

    /// Creates an empty, ready-to-insert table. Untimed setup.
    fn create_table(&self, table: &str) -> Result<()>;
    fn insert_each(&self, table: &str, people: &[Person]) -> Result<()>;
    /// Everything in one `insert_many` / one transaction.
    fn insert_batch(&self, table: &str, people: &[Person]) -> Result<()>;
    /// Adds a secondary index on `age`.
    fn index_age(&self, table: &str) -> Result<()>;

    fn find_by_id(&self, table: &str, id: i64) -> Result<Option<Person>>;
    fn find_by_city(&self, table: &str, city: &str) -> Result<Vec<Person>>;
    fn find_by_age(&self, table: &str, age: i64) -> Result<Vec<Person>>;

    /// Every record, in full.
    fn select_all(&self, table: &str) -> Result<usize>;
    /// Only the names of the people in one city.
    fn select_names(&self, table: &str, city: &str) -> Result<usize>;

    /// Number of groups: per-city count and average score.
    fn group_by_city(&self, table: &str) -> Result<usize>;
    /// Sum of the score of all active people.
    fn sum_active(&self, table: &str) -> Result<f64>;
    /// The ten highest scores, best first.
    fn top_scores(&self, table: &str) -> Result<Vec<i64>>;

    fn update_one(&self, table: &str, id: i64) -> Result<usize>;
    fn update_city(&self, table: &str, city: &str) -> Result<usize>;
    fn delete_one(&self, table: &str, id: i64) -> Result<usize>;
    fn delete_city(&self, table: &str, city: &str) -> Result<usize>;
}
