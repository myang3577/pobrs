use super::super::assert_inc;

#[test]
fn parses_decay_inflicted() {
    for (line, value) in [
        ("17% increased Decay inflicted", 17.0),
        ("41% increased Decay inflicted", 41.0),
        ("31% increased amount of Decay Inflicted", 31.0),
    ] {
        assert_inc(line, "DecayInflicted", value);
    }
}
