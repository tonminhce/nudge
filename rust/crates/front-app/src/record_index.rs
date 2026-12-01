    fn the_loading_state_renders_skeleton_rows_instead_of_a_text_label() {
        let owner = Owner::default();
        let html = owner.with(|| {
            let columns = RwSignal::new(vec![
                metadata_field("name", "FULL_NAME"),
                metadata_field("company", "RELATION"),
            ]);
            let state = RecordTableState {
                columns,
                can_merge: Memo::new(|_| true),
                selected_records: RwSignal::new(Vec::<Value>::new()),
                label_field_id: RwSignal::new(Some(String::from("name"))),
            };
            Memo::new(move |_| {
                view! {
                    <div class="record-loading record-table-skeleton-host">
                        <div
                            class="record-table record-table-skeleton"
                            role="table"
                            aria-label="Records"
                            aria-busy="true"
                        >
                            <div class="record-table-body record-table-skeleton-body" role="rowgroup">
                                {(0..RECORD_TABLE_SKELETON_ROW_COUNT)
                                    .map(|index| record_table_skeleton_row(state, index))
                                    .collect_view()}
                            </div>
                        </div>
                    </div>
                }
                .into_view()
                .to_html()
            })
            .get_untracked()
        });
        let nodes = rendered_nodes(&html);
        let skeleton_rows: Vec<_> = nodes
            .iter()
            .filter(|node| node.has_class("record-table-skeleton-row"))
            .collect();
        assert_eq!(
            skeleton_rows.len(),
            RECORD_TABLE_SKELETON_ROW_COUNT,
            "the loading state fills a full virtual viewport of row slots"
        );
        assert!(
            nodes
                .iter()
                .all(|node| !node.has_class("record-table-skeleton-row")
                    || node.attribute("aria-hidden").as_deref() == Some("true")),
            "skeleton rows are hidden from assistive technology"
        );
        assert!(
            nodes
                .iter()
                .any(|node| node.has_class("record-skeleton-block")),
            "each skeleton cell shows a shimmer block placeholder"
        );
        let table = nodes
            .iter()
            .find(|node| node.has_class("record-table-skeleton"))
            .expect("skeleton table");
        assert_eq!(
            table.attribute("aria-busy").as_deref(),
            Some("true"),
            "the loading table announces itself as busy"
        );
        assert!(
            !html.contains("Loading records"),
            "the loading state shows row slots, not a text label"        );
    }

    #[test]
    fn load_signature_only_moves_when_a_query_input_moves() {
        let rule = FilterRule {
            field: String::from("name"),
            operator: FilterOperator::Eq,
            value: String::from("Ada"),
        };
        let edited = FilterRule {
            value: String::from("Grace"),
            ..rule.clone()
        };
        let base = load_signature("people", "", RecordSort::NameAsc, &[rule.clone()]);
        assert_eq!(
            base,
            load_signature("people", "", RecordSort::NameAsc, &[rule.clone()])
        );
        assert_ne!(
            base,
            load_signature("companies", "", RecordSort::NameAsc, &[rule.clone()])
        );
        assert_ne!(
            base,
            load_signature("people", "ada", RecordSort::NameAsc, &[rule.clone()])
        );
        assert_ne!(
            base,
            load_signature("people", "", RecordSort::NameDesc, &[rule.clone()])
        );
        assert_ne!(base, load_signature("people", "", RecordSort::NameAsc, &[]));
        assert_ne!(
            base,
            load_signature("people", "", RecordSort::NameAsc, &[edited])
        );
    }
}
