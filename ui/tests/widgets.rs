use ui::widgets::split_cents;

#[test]
fn the_cents_are_split_from_the_amount() {
    assert_eq!(split_cents("R$ 1.234,50"), ("R$ 1.234", ",50"));
    assert_eq!(split_cents("-R$ 0,01"), ("-R$ 0", ",01"));
    assert_eq!(split_cents("—"), ("—", ""));
}
