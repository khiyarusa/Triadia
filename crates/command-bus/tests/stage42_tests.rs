use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::content_hash;
use ir::graph::*;
use ir::types::*;
use proptest::prelude::*;

fn graph_project() -> Project {
    let mut p = ir::slice_project("proj-s42-bus", "گراف", "Graph bus");
    let demo = graph_template("behaviour-demo").unwrap();
    p.graph = GraphConfig {
        schema_version: GRAPH_SCHEMA_VERSION,
        active_graph_id: demo.id.clone(),
        graphs: vec![demo],
        layout_rtl: false,
    };
    p
}
fn actor() -> Actor {
    Actor::user()
}
fn cfg(demo: BehaviorGraph) -> GraphConfig {
    GraphConfig {
        schema_version: GRAPH_SCHEMA_VERSION,
        active_graph_id: demo.id.clone(),
        graphs: vec![demo],
        layout_rtl: false,
    }
}
fn edit_demo(amount: f64, add_node: bool) -> BehaviorGraph {
    let mut g = graph_template("behaviour-demo").unwrap();
    g.nodes
        .iter_mut()
        .find(|n| n.id == "n_amount")
        .unwrap()
        .amount = amount;
    if add_node {
        g.nodes.push(GraphNode {
            id: "n_extra".into(),
            kind: "action_text".into(),
            var: String::new(),
            op: String::new(),
            amount: 1.0,
            flag: false,
            text: "extra".into(),
            seconds: 0.0,
            value: serde_json::Value::Null,
            x: 900.0,
            y: 500.0,
        });
    }
    g
}

#[test]
fn stage42_graph_command_preview_diff_undo_redo_and_invalid_rejected() {
    let mut bus = CommandBus::new(graph_project());
    let initial = content_hash(bus.project()).unwrap();
    let new_cfg = cfg(edit_demo(15.0, true));
    let cmd = Command::SetGraphConfig {
        graph: new_cfg.clone(),
    };
    let preview = bus.preview_transaction(std::slice::from_ref(&cmd)).unwrap();
    assert!(preview
        .diff
        .summary_en
        .contains("Graph nodes changed from 12 to 13"));
    assert!(preview.diff.summary_fa.contains("گره‌های گراف"));
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
    assert!(preview.confirmation.required);
    let outcome = bus.apply_batch(actor(), vec![cmd], true, None).unwrap();
    assert!(outcome.diff.summary_en.contains("Graph nodes changed"));
    assert_eq!(bus.project().graph.active_graph_id, "behaviour-demo");
    assert_eq!(
        bus.project()
            .graph
            .active()
            .unwrap()
            .nodes
            .iter()
            .find(|n| n.id == "n_amount")
            .unwrap()
            .amount,
        15.0
    );
    // Undo exact then redo exact.
    let undone = bus.undo().unwrap();
    assert_eq!(content_hash(&undone).unwrap(), initial);
    let redone = bus.redo().unwrap();
    assert_eq!(redone.graph, new_cfg);
    // Invalid graph (bad pin type) rejected by apply_command and bus.
    let mut bad = edit_demo(15.0, true);
    bad.edges.push(GraphEdge {
        id: "bad".into(),
        from: "n_start".into(),
        from_pin: "exec".into(),
        to: "n_hello".into(),
        to_pin: "text".into(),
    });
    let before_bad = content_hash(bus.project()).unwrap();
    let err = apply_command(
        &mut bus.project().clone(),
        &Command::SetGraphConfig {
            graph: cfg(bad.clone()),
        },
    )
    .unwrap_err();
    assert_eq!(err.code, "GRAPH_BAD_EDGE");
    let err2 = bus
        .apply_batch(
            actor(),
            vec![Command::SetGraphConfig { graph: cfg(bad) }],
            true,
            None,
        )
        .unwrap_err();
    assert_eq!(err2.code, "GRAPH_BAD_EDGE");
    assert_eq!(content_hash(bus.project()).unwrap(), before_bad);
    // Layout RTL option diff and inverse.
    let mut rtl = edit_demo(15.0, true);
    rtl.edges.pop();
    rtl.nodes.retain(|n| n.id != "n_extra");
    let mut c = cfg(rtl);
    c.layout_rtl = true;
    let o = bus
        .apply_batch(
            actor(),
            vec![Command::SetGraphConfig { graph: c }],
            true,
            None,
        )
        .unwrap();
    assert!(o.diff.summary_en.contains("right-to-left"));
    bus.undo().unwrap();
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn stage42_undo_all_after_graph_command_sequence_restores_hash(
        steps in prop::collection::vec((0u8..4, 1u8..20), 1..8),
    ) {
        let mut bus = CommandBus::new(graph_project());
        let initial = content_hash(bus.project()).unwrap();
        let mut amount = 12u8;
        for (kind, delta) in steps {
            amount = amount.saturating_add(delta);
            let mut g = graph_template("behaviour-demo").unwrap();
            g.nodes.iter_mut().find(|n| n.id == "n_amount").unwrap().amount = amount as f64;
            let mut c = cfg(g);
            match kind {
                0 => c.layout_rtl = true,
                1 => {
                    let t = graph_template("coin-collect").unwrap();
                    c.graphs.push(t);
                }
                2 => {
                    let t = graph_template("score-win").unwrap();
                    c.graphs.push(t);
                    c.active_graph_id = "score-win".into();
                }
                _ => c.layout_rtl = false,
            }
            let _ = bus.apply_batch(actor(), vec![Command::SetGraphConfig { graph: c }], true, None);
        }
        while bus.undo().is_ok() {}
        prop_assert_eq!(content_hash(bus.project()).unwrap(), initial);
    }
}
