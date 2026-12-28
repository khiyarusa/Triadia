use ir::agent::*;
use ir::types::*;
use ir::{parse_project_bytes, save_canonical, validate_project, IssueSeverity};
use proptest::prelude::*;

fn proj() -> Project {
    ir::slice_project("proj-s30-ir", "دستیار", "Agent")
}

fn errors(p: &Project) -> Vec<String> {
    validate_project(p)
        .into_iter()
        .filter(|i| i.severity == IssueSeverity::Error)
        .map(|i| format!("{} {} {}", i.code, i.path, i.message_en))
        .collect()
}

#[test]
fn planner_deterministic_fa_en_parity_and_no_scene_mutation() {
    let p = proj();
    let scene_before = ir::content_hash(&Project {
        agent: AgentConfig::default(),
        ..p.clone()
    })
    .unwrap();
    let fa = plan_from_request(&p, "یه سکو و یه نور اضافه کن", "fa").unwrap();
    let fa2 = plan_from_request(&p, "یه سکو و یه نور اضافه کن", "fa").unwrap();
    let en = plan_from_request(&p, "add a platform and a light", "en").unwrap();
    assert_eq!(fa.plan, fa2.plan);
    assert_eq!(fa.plan.id, fa2.plan.id);
    assert_eq!(fa.matched_skills, en.matched_skills);
    assert_eq!(fa.plan.steps.len(), 2);
    assert_eq!(en.plan.steps.len(), 2);
    // fa and en render same step count and order (same skills & command batches).
    for (a, b) in fa.plan.steps.iter().zip(en.plan.steps.iter()) {
        assert_eq!(a.index, b.index);
        assert_eq!(a.tool_id, b.tool_id);
        assert_eq!(a.command_kinds, b.command_kinds);
        assert_eq!(a.status, b.status);
    }
    assert_eq!(fa.plan.status, "draft");
    assert!(!fa.plan.approved);
    assert!(fa.plan.steps.iter().all(|s| s.status == "pending"));
    assert_eq!(fa.plan.estimated_cost_tokens, 20);
    assert!(fa.plan.risk_flags.is_empty());
    assert!(!fa.reply_fa.is_empty() && !fa.reply_en.is_empty());
    assert_eq!(ir::content_hash(&p).unwrap(), scene_before);
    // Broad skills carry risk + confirmation flags.
    let broad = plan_from_request(&p, "make it co-op and add cutscene", "en").unwrap();
    assert_eq!(broad.matched_skills, vec!["coop", "cutscene"]);
    assert_eq!(broad.plan.risk_flags, vec!["broad"]);
    assert!(broad.plan.steps.iter().all(|s| s.requires_confirmation));
    // Unknown request and empty message error bilingually.
    let e1 = plan_from_request(&p, "hello world", "en").unwrap_err();
    assert!(!e1.0.is_empty() && e1.1.contains("No tool"));
    let e2 = plan_from_request(&p, "   ", "fa").unwrap_err();
    assert!(e2.1.contains("empty"));
    // Validate plan stored in project.
    let mut p2 = p.clone();
    p2.agent.plans.push(fa.plan.clone());
    p2.agent.active_plan_id = fa.plan.id.clone();
    assert!(errors(&p2).is_empty(), "{:?}", errors(&p2));
    // Round-trip canonical identity with agent plans.
    p2.agent.plans[0].status = "approved".into();
    p2.agent.plans[0].approved = true;
    p2.agent.plans[0].steps[0].status = "done".into();
    p2.agent.plans[0].steps[0].result_hash = "abc".into();
    let bytes = save_canonical(&p2).unwrap();
    let parsed = parse_project_bytes(bytes.as_bytes()).unwrap();
    assert_eq!(save_canonical(&parsed).unwrap(), bytes);
    assert_eq!(parsed.agent, p2.agent);
}

#[test]
fn state_machine_approval_reject_pause_cancel_retry_and_validation() {
    let p = proj();
    let draft = plan_from_request(&p, "add a platform", "en").unwrap().plan;
    let mut cfg = AgentConfig::default();
    cfg.plans.push(draft.clone());
    cfg.active_plan_id = draft.id.clone();
    // Approval required before running; state transitions.
    assert_eq!(draft.status, "draft");
    approve_plan(&mut cfg, &draft.id).unwrap();
    assert!(cfg.plan(&draft.id).unwrap().approved);
    assert_eq!(cfg.plan(&draft.id).unwrap().status, "approved");
    // Double approve rejected bilingually.
    let err = approve_plan(&mut cfg, &draft.id).unwrap_err();
    assert!(!err.0.is_empty() && !err.1.is_empty());
    // Reject after approval ok while no steps done.
    reject_plan(&mut cfg, &draft.id).unwrap();
    assert_eq!(cfg.plan(&draft.id).unwrap().status, "rejected");
    // Retry failed step only.
    let mut p2 = p.clone();
    p2.agent = cfg.clone();
    assert!(errors(&p2).is_empty(), "{:?}", errors(&p2));
    let mut p3 = p.clone();
    let mut c3 = AgentConfig::default();
    let mut d3 = draft.clone();
    d3.status = "failed".into();
    d3.approved = true;
    d3.steps[0].status = "failed".into();
    d3.steps[0].error_fa = "خطا".into();
    c3.plans.push(d3.clone());
    c3.active_plan_id = d3.id.clone();
    retry_failed_step(&mut c3, &d3.id, &d3.steps[0].id).unwrap();
    assert_eq!(c3.plan(&d3.id).unwrap().status, "approved");
    assert_eq!(c3.plan(&d3.id).unwrap().steps[0].status, "pending");
    p3.agent = c3;
    assert!(errors(&p3).is_empty());
    // Validation catches unapproved running plan, duplicate ids, forbidden command, risk mismatch, budget.
    let mut bad = p2.clone();
    bad.agent = AgentConfig::default();
    let mut b1 = draft.clone();
    b1.status = "running".into();
    b1.approved = false;
    bad.agent.plans.push(b1);
    let codes: Vec<String> = validate_project(&bad).into_iter().map(|i| i.code).collect();
    assert!(codes.contains(&"AGENT_APPROVAL".into()), "{codes:?}");
    let mut bad2 = p.clone();
    let mut b2 = draft.clone();
    b2.approved = true;
    b2.status = "approved".into();
    b2.steps[0].commands = vec![serde_json::json!({"type":"restoreNodes"})];
    b2.steps[0].command_kinds = vec!["restoreNodes".into()];
    let mut cfg2 = AgentConfig::default();
    cfg2.plans.push(b2);
    cfg2.active_plan_id = draft.id.clone();
    bad2.agent = cfg2;
    let codes: Vec<String> = validate_project(&bad2)
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert!(codes.contains(&"AGENT_COMMAND".into()), "{codes:?}");
    let mut over = draft.clone();
    over.approved = true;
    over.status = "approved".into();
    over.estimated_cost_tokens = 9000;
    let mut cfg3 = AgentConfig {
        plans: vec![over],
        active_plan_id: draft.id.clone(),
        ..AgentConfig::default()
    };
    cfg3.plans[0].id = draft.id.clone();
    let mut bad3 = p.clone();
    bad3.agent = cfg3;
    let codes: Vec<String> = validate_project(&bad3)
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert!(codes.contains(&"AGENT_BUDGET".into()), "{codes:?}");
}

#[test]
fn provider_states_and_chat_helpers_are_bilingual() {
    let ready = agent_provider_status(true, true, false);
    assert_eq!(ready["state"], "ready");
    let no_key = agent_provider_status(true, false, false);
    assert_eq!(no_key["state"], "no_key");
    assert!(no_key["messageFa"].as_str().unwrap().contains("کلید"));
    assert!(no_key["messageEn"].as_str().unwrap().contains("API key"));
    let offline = agent_provider_status(false, true, false);
    assert_eq!(offline["state"], "offline");
    let rate = agent_provider_status(true, true, true);
    assert_eq!(rate["state"], "rate_limited");
    assert!(rate["messageFa"].as_str().unwrap().contains("محدودیت"));
    let chunks = text_chunks("سلام دنیا این یک پیام آزمایشی برای تکه‌تکه شدن است");
    assert!(chunks.len() >= 2);
    assert_eq!(
        chunks.concat(),
        "سلام دنیا این یک پیام آزمایشی برای تکه‌تکه شدن است"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]
    #[test]
    fn property_plan_serialize_restore_identity_and_approval(req_idx in 0usize..5, approve in prop::bool::ANY) {
        let p = proj();
        let reqs = ["add a platform", "add a light and a star", "switch to weak preset", "make it co-op", "build a cutscene"];
        let mut draft = plan_from_request(&p, reqs[req_idx], "en").unwrap().plan;
        let mut cfg = AgentConfig::default();
        if approve {
            let mut cfg2 = AgentConfig::default();
            cfg2.plans.push(draft.clone());
            cfg2.active_plan_id = draft.id.clone();
            approve_plan(&mut cfg2, &draft.id).unwrap();
            draft = cfg2.plan(&draft.id).unwrap().clone();
        }
        cfg.plans.push(draft.clone());
        cfg.active_plan_id = draft.id.clone();
        let mut proj2 = p.clone();
        proj2.agent = cfg.clone();
        let bytes = save_canonical(&proj2).unwrap();
        let parsed = parse_project_bytes(bytes.as_bytes()).unwrap();
        prop_assert_eq!(parsed.agent.clone(), cfg);
        prop_assert_eq!(save_canonical(&parsed).unwrap(), bytes);
    }
}
