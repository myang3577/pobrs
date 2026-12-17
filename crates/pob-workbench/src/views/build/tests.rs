use super::*;

#[test]
fn build_view_preserves_each_non_finite_stat_kind() -> Result<(), Box<dyn std::error::Error>> {
    let doc = BuildDocument::parse(
        "<PathOfBuilding><Build level=\"1\" className=\"Marauder\"/></PathOfBuilding>",
    )?;
    let mut output = UnifiedCalcOutput::empty(Game::Poe1);
    output.stats = BTreeMap::from([
        ("Life".to_owned(), 100.0),
        ("ChaosDotEHP".to_owned(), f64::INFINITY),
        ("Down".to_owned(), f64::NEG_INFINITY),
        ("SelfStunChance".to_owned(), f64::NAN),
    ]);
    let view = build_view(
        &doc,
        None,
        None,
        Some(output),
        AllocationCounts::default(),
        SessionView::default(),
        &mut ItemViewCache::default(),
    )?;
    assert_eq!(view.stats, BTreeMap::from([("Life".to_owned(), 100.0)]));
    assert_eq!(
        view.non_finite_stats,
        BTreeMap::from([
            ("ChaosDotEHP".to_owned(), NonFiniteKind::Inf),
            ("Down".to_owned(), NonFiniteKind::NegInf),
            ("SelfStunChance".to_owned(), NonFiniteKind::Nan),
        ])
    );
    let json = serde_json::to_value(&view)?;
    assert_eq!(
        json["non_finite_stats"],
        serde_json::json!({
            "ChaosDotEHP": "inf",
            "Down": "-inf",
            "SelfStunChance": "nan",
        })
    );
    assert!(
        json["stats"]
            .as_object()
            .is_some_and(|stats| { stats.values().all(serde_json::Value::is_number) })
    );
    Ok(())
}

#[test]
fn view_reports_the_tree_version_of_the_active_spec() -> Result<(), Box<dyn std::error::Error>> {
    let mut doc = BuildDocument::parse(
        "<PathOfBuilding><Build level=\"1\" className=\"Marauder\"/>\
         <Tree activeSpec=\"2\"><Spec treeVersion=\"3_29\" classId=\"1\"/>\
         <Spec treeVersion=\"3_30\" classId=\"1\"/><Spec classId=\"1\"/></Tree>\
         </PathOfBuilding>",
    )?;
    let version = |doc: &BuildDocument| {
        let view = build_view(
            doc,
            None,
            None,
            None,
            AllocationCounts::default(),
            SessionView::default(),
            &mut ItemViewCache::default(),
        )?;
        Ok::<_, AppError>(view.tree_version)
    };
    assert_eq!(version(&doc)?.as_deref(), Some("3_30"));
    doc.active_spec = 1;
    assert_eq!(version(&doc)?.as_deref(), Some("3_29"));
    doc.active_spec = 3;
    assert_eq!(version(&doc)?, None);
    let json = serde_json::to_value(build_view(
        &doc,
        None,
        None,
        None,
        AllocationCounts::default(),
        SessionView::default(),
        &mut ItemViewCache::default(),
    )?)?;
    assert!(json["tree_version"].is_null());
    Ok(())
}

#[test]
fn view_reports_the_weapon_set_nodes_of_the_active_spec() -> Result<(), Box<dyn std::error::Error>>
{
    let doc = BuildDocument::parse(
        "<PathOfBuilding2><Build level=\"1\" className=\"Witch\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2,3,4,5\">\
         <WeaponSet1 nodes=\"2,3\"/><WeaponSet2 nodes=\"4\"/><WeaponSet3 nodes=\"5\"/></Spec>\
         <Spec classId=\"1\"/></Tree></PathOfBuilding2>",
    )?;
    let view = build_view(
        &doc,
        None,
        None,
        None,
        AllocationCounts::default(),
        SessionView::default(),
        &mut ItemViewCache::default(),
    )?;
    assert_eq!(view.weapon_set_nodes, [vec![2, 3], vec![4], vec![5]]);
    let json = serde_json::to_value(&view)?;
    assert_eq!(
        json["weapon_set_nodes"],
        serde_json::json!([[2, 3], [4], [5]])
    );

    let mut other = doc;
    other.active_spec = 2;
    let view = build_view(
        &other,
        None,
        None,
        None,
        AllocationCounts::default(),
        SessionView::default(),
        &mut ItemViewCache::default(),
    )?;
    assert!(view.weapon_set_nodes.iter().all(Vec::is_empty));
    Ok(())
}
