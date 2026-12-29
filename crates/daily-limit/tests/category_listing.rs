//! Listagem das categorias para a aba Categorias (DV2).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use daily_limit::in_memory::InMemorySpendingCategoryRepository;
use daily_limit::{SpendingCategory, SpendingCategoryId, SpendingCategoryRepository};

fn category(id: &str, name: &str) -> SpendingCategory {
    SpendingCategory::new(SpendingCategoryId::new(id).unwrap(), name, "BRL").unwrap()
}

#[test]
fn all_lists_every_category_with_its_version() {
    let repo = InMemorySpendingCategoryRepository::default();
    assert!(repo.all().unwrap().is_empty());
    repo.add(&mut category("mercado", "Mercado")).unwrap();
    repo.add(&mut category("lazer", "Lazer")).unwrap();
    let mut names: Vec<(String, u64)> = repo
        .all()
        .unwrap()
        .iter()
        .map(|c| (c.name().to_owned(), c.version()))
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec![("Lazer".to_owned(), 1), ("Mercado".to_owned(), 1)]
    );
}
